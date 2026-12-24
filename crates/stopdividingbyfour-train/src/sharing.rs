//! Which fit each tokenizer uses, as recorded in `[fits]` of the source lock.
//!
//! A tokenizer reuses another one's fit when the train rows show that this costs at most
//! [`MAX_OVERALL`] and [`MAX_DOMAIN`]. Otherwise it gets a fit of its own, so uncertainty leads to
//! an own fit. Vendor, age and algorithm are not inputs.

use std::{collections::BTreeMap, fmt};

use rayon::prelude::*;

use crate::{
    dataset::Row,
    eval::{ape, paired},
    labels::Labels,
};

/// The highest upper bound on the increase of the weighted error.
pub const MAX_OVERALL: f64 = 0.0025;
/// The highest upper bound on the increase of the error in any one domain.
pub const MAX_DOMAIN: f64 = 0.01;

/// One tokenizer's counts of the train rows, and the estimates of the fits that did not see each
/// row's document. Validation and test counts reach the rule only through the check for equal
/// counts on every split.
pub struct Candidate<'a> {
    pub id: &'a str,
    pub counts: &'a [usize],
    pub out_of_fold: &'a [usize],
}

/// Upper bounds on the error that a tokenizer adds by using a donor's fit instead of its own.
#[derive(Debug)]
pub struct Cost {
    pub overall: f64,
    pub domain: f64,
    /// The domain with the highest bound.
    pub worst: String,
}

impl Cost {
    pub fn allowed(&self) -> bool {
        self.overall <= MAX_OVERALL && self.domain <= MAX_DOMAIN
    }
}

impl fmt::Display for Cost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (overall, domain) = (100.0 * self.overall, 100.0 * self.domain);
        write!(f, "{overall:+.2} overall, {domain:+.2} in {}", self.worst)
    }
}

pub fn cost(rows: &[Row], target: &Candidate, donor: &Candidate) -> Cost {
    let estimates = donor.out_of_fold.iter().zip(target.out_of_fold);
    let added: Vec<_> = estimates
        .zip(target.counts)
        .map(|((&donor, &own), &count)| ape(donor, count) - ape(own, count))
        .collect();
    let bounds = paired(rows, &added);
    let worst = bounds
        .domains
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let (worst, domain) = worst.unwrap_or(("no domain".into(), f64::INFINITY));
    Cost {
        overall: bounds.overall,
        domain,
        worst,
    }
}

/// The donors by overall cost, then by ID.
pub fn rank<'a>(
    rows: &[Row],
    target: &Candidate,
    donors: &[Candidate<'a>],
) -> Vec<(&'a str, Cost)> {
    let costs = donors
        .par_iter()
        .map(|donor| (donor.id, cost(rows, target, donor)));
    let mut ranked: Vec<_> = costs.collect();
    ranked.sort_by(|(a, x), (b, y)| x.overall.total_cmp(&y.overall).then(a.cmp(b)));
    ranked
}

/// The donor of each tokenizer. A tokenizer with a fit of its own maps to itself.
type Fits = BTreeMap<String, String>;

struct Decision {
    donor: String,
    reason: String,
}

/// What the rule compares. Only tokenizers with an entry in `out_of_fold` can get or give a fit.
#[derive(Clone, Copy)]
pub struct Sharing<'a> {
    pub rows: &'a [Row],
    pub labels: &'a BTreeMap<String, Labels>,
    pub out_of_fold: &'a BTreeMap<String, Vec<usize>>,
}

impl<'a> Sharing<'a> {
    fn candidate<'b>(self, id: &'b str) -> Candidate<'b>
    where
        'a: 'b,
    {
        Candidate {
            id,
            counts: self.labels[id].split("train"),
            out_of_fold: &self.out_of_fold[id],
        }
    }

    fn equal(self, a: &str, b: &str) -> bool {
        self.labels[a].counts == self.labels[b].counts
    }

    /// Local fits must not depend on a provider's counts.
    fn eligible(self, target: &str, donor: &str) -> bool {
        donor != target
            && self.out_of_fold.contains_key(donor)
            && (self.labels[target].hosted() || !self.labels[donor].hosted())
    }

    /// Whether `target` can use `donor`'s fit.
    pub fn allows(self, target: &str, donor: &str) -> bool {
        self.eligible(target, donor)
            && (self.equal(target, donor)
                || cost(self.rows, &self.candidate(target), &self.candidate(donor)).allowed())
    }

    fn decide(self, fits: &Fits, target: &str) -> Decision {
        let donors: Vec<&str> = fits
            .iter()
            .filter(|&(id, donor)| id == donor && self.eligible(target, id))
            .map(|(id, _)| id.as_str())
            .collect();
        if let Some(donor) = donors.iter().find(|donor| self.equal(target, donor)) {
            return Decision {
                donor: donor.to_string(),
                reason: "equal counts".into(),
            };
        }
        let candidates: Vec<_> = donors.iter().map(|id| self.candidate(id)).collect();
        let ranked = rank(self.rows, &self.candidate(target), &candidates);
        if let Some((donor, cost)) = ranked.iter().find(|(_, cost)| cost.allowed()) {
            return Decision {
                donor: donor.to_string(),
                reason: cost.to_string(),
            };
        }
        let closest = ranked.first();
        Decision {
            donor: target.to_owned(),
            reason: closest.map_or("no other fit".into(), |(id, cost)| {
                format!("closest {id}: {cost}")
            }),
        }
    }

    /// Gives every candidate without a row one, then replaces rows whose donor is no longer
    /// allowed. Tokenizers that have a fit of their own keep it. Describes each new row.
    pub fn assign(self, fits: &mut Fits) -> BTreeMap<String, String> {
        let mut decided = BTreeMap::new();
        let mut decide = |fits: &mut Fits, id: &String| {
            let Decision { donor, reason } = self.decide(fits, id);
            let text = if donor == *id {
                format!("own, {reason}")
            } else {
                format!("from {donor}: {reason}")
            };
            decided.insert(id.clone(), text);
            fits.insert(id.clone(), donor);
        };
        for id in self.out_of_fold.keys() {
            if !fits.contains_key(id) {
                decide(fits, id);
            }
        }
        for id in self.out_of_fold.keys() {
            let donor = &fits[id];
            if donor != id && !(fits.get(donor) == Some(donor) && self.allows(id, donor)) {
                decide(fits, id);
            }
        }
        decided
    }

    /// Own fits that the rule would no longer add. Deleting such a row lets it be decided again.
    pub fn suggestions(self, fits: &Fits) -> Vec<String> {
        let own = fits
            .par_iter()
            .filter(|&(id, donor)| id == donor && self.out_of_fold.contains_key(id));
        own.filter_map(|(id, _)| {
            let Decision { donor, reason } = self.decide(fits, id);
            (donor != *id).then(|| format!("note: {id} could reuse {donor}: {reason}"))
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};

    use super::*;
    use crate::{fit, testing, training, workspace};

    const DOCUMENTS: usize = 20;

    /// Two corpus groups with one row per document.
    fn rows() -> Vec<Row> {
        let group = |domain: &'static str| {
            (0..DOCUMENTS).map(move |doc| Row {
                text: "text".into(),
                domain: domain.into(),
                doc,
            })
        };
        group("prompt").chain(group("wiki-xx")).collect()
    }

    /// Estimates of 1000 tokens per row, off by `prompt` and `wiki` tokens and a small error that
    /// differs between documents.
    fn estimates(prompt: usize, wiki: usize) -> Vec<usize> {
        let domain = |error: usize| (0..DOCUMENTS).map(move |doc| 1000 + error + doc % 2);
        domain(prompt).chain(domain(wiki)).collect()
    }

    #[rstest]
    fn donors_are_ranked_by_overall_cost_within_both_limits() {
        let rows = rows();
        let counts = vec![1000; rows.len()];
        let own = estimates(0, 0);
        let candidate = |id, out_of_fold| Candidate {
            id,
            counts: &counts,
            out_of_fold,
        };
        let (twin, one_domain, distant) = (estimates(1, 1), estimates(0, 15), estimates(10, 10));
        let ranked = rank(
            &rows,
            &candidate("target", &own),
            &[
                candidate("distant", &distant),
                candidate("one-domain", &one_domain),
                candidate("z-twin", &twin),
                candidate("a-twin", &twin),
            ],
        );
        let summary: Vec<_> = ranked
            .iter()
            .map(|(id, cost)| (*id, cost.allowed(), cost.worst.as_str()))
            .collect();
        assert_eq!(ranked[0].1.to_string(), "+0.10 overall, +0.10 in wiki-xx");
        assert_eq!(
            summary,
            [
                ("a-twin", true, "wiki-xx"),
                ("z-twin", true, "wiki-xx"),
                ("one-domain", false, "wiki-xx"),
                ("distant", false, "wiki-xx"),
            ]
        );
        let one_domain = &ranked[2].1;
        assert!(one_domain.overall <= MAX_OVERALL && one_domain.domain > MAX_DOMAIN);
    }

    #[rstest]
    #[case::at_the_limits(0.0025, 0.01, true)]
    #[case::overall(0.0025 + 1e-9, 0.0, false)]
    #[case::one_domain(0.0, 0.01 + 1e-9, false)]
    #[case::unknown(f64::NAN, 0.0, false)]
    fn both_limits_apply(#[case] overall: f64, #[case] domain: f64, #[case] allowed: bool) {
        let worst = String::new();
        let cost = Cost {
            overall,
            domain,
            worst,
        };
        assert_eq!(cost.allowed(), allowed);
    }

    #[derive(Default)]
    struct World {
        labels: BTreeMap<String, Labels>,
        out_of_fold: BTreeMap<String, Vec<usize>>,
    }

    impl World {
        /// Adds a tokenizer whose own fit estimates `count` tokens for every row, exactly.
        fn add(mut self, id: &str, hosted: bool, count: usize) -> Self {
            let source = if hosted {
                serde_json::json!({"type": "raw_text_counts", "model": id})
            } else {
                serde_json::json!({"type": "tiktoken", "encoding": id})
            };
            let counts = vec![count; 2 * DOCUMENTS];
            let labels = serde_json::json!({
                "tokenizer_id": id,
                "source": source,
                "corpus_sha256": "",
                "fixtures_sha256": "",
                "counts": {"train": counts, "validation": [count]},
            });
            let labels = serde_json::from_value(labels).unwrap();
            self.labels.insert(id.into(), labels);
            self.out_of_fold.insert(id.into(), counts);
            self
        }

        /// Replaces the estimates of a tokenizer's own fit.
        fn estimating(mut self, id: &str, estimates: Vec<usize>) -> Self {
            self.out_of_fold.insert(id.into(), estimates);
            self
        }

        /// Runs `assign` and checks that a second run changes nothing.
        fn assign(&self, fits: &[(&str, &str)]) -> (Vec<(String, String)>, Vec<String>) {
            let rows = rows();
            let sharing = Sharing {
                rows: &rows,
                labels: &self.labels,
                out_of_fold: &self.out_of_fold,
            };
            let mut fits: Fits = fits
                .iter()
                .map(|&(id, donor)| (id.into(), donor.into()))
                .collect();
            let decided = sharing.assign(&mut fits);
            let result = fits.clone();
            assert!(sharing.assign(&mut fits).is_empty());
            assert_eq!(fits, result);
            let decided = decided.into_iter().map(|(id, why)| format!("{id} {why}"));
            (result.into_iter().collect(), decided.collect())
        }
    }

    fn world() -> World {
        World::default()
            .add("a", false, 1000)
            .add("b", false, 1000)
            .add("far", false, 2000)
    }

    #[rstest]
    #[case::first_equal_donor(world(), &[("a", "a"), ("far", "far")], "b", "a")]
    #[case::near_donor(world().add("near", false, 1001), &[("a", "a"), ("b", "a"), ("far", "far")], "near", "a")]
    #[case::hosted_from_local(world().add("hosted", true, 1000), &[("a", "a"), ("b", "a"), ("far", "far")], "hosted", "a")]
    #[case::hosted_from_hosted(
        World::default().add("h1", true, 1000).add("h2", true, 1000), &[("h1", "h1")], "h2", "h1"
    )]
    #[case::local_never_from_hosted(
        World::default().add("hosted", true, 1000).add("local", false, 1000), &[("hosted", "hosted")], "local", "local"
    )]
    #[case::cheapest_donor_within_both_limits(
        World::default()
            .add("target", false, 1000).estimating("target", estimates(0, 0))
            .add("one-domain", false, 1001).estimating("one-domain", estimates(0, 11))
            .add("twin", false, 1002).estimating("twin", estimates(2, 2)),
        &[("one-domain", "one-domain"), ("twin", "twin")], "target", "twin"
    )]
    #[case::distant(world(), &[("a", "a"), ("b", "a")], "far", "far")]
    fn an_undecided_tokenizer_gets_one_row(
        #[case] world: World,
        #[case] fits: &[(&str, &str)],
        #[case] id: &str,
        #[case] donor: &str,
    ) {
        let (result, decided) = world.assign(fits);
        let mut expected = fits.to_vec();
        expected.push((id, donor));
        expected.sort();
        let result: Vec<_> = result.iter().map(|(a, b)| (&**a, &**b)).collect();
        assert_eq!(result, expected);
        assert_eq!(decided.len(), 1);
        assert!(decided[0].starts_with(id), "{decided:?}");
    }

    #[rstest]
    fn decisions_name_the_closest_fit() {
        let world = World::default().add("a", false, 1000).add("b", false, 1100);
        let (_, decided) = world.assign(&[]);
        assert_eq!(decided[0], "a own, no other fit");
        assert_eq!(
            decided[1],
            "b own, closest a: +9.09 overall, +9.09 in wiki-xx"
        );
    }

    #[rstest]
    #[case::donor_of_a_pair_stays_the_owner(&[("b", "a"), ("far", "far")], &[("a", "a"), ("b", "a"), ("far", "far")], 1)]
    #[case::donor_after_its_dependent_stays_the_owner(&[("a", "b"), ("far", "far")], &[("a", "b"), ("b", "b"), ("far", "far")], 1)]
    #[case::donor_without_a_row_of_its_own(&[("a", "b"), ("b", "a"), ("far", "far")], &[("a", "a"), ("b", "a"), ("far", "far")], 1)]
    #[case::counts_diverged(&[("a", "a"), ("b", "a"), ("far", "a")], &[("a", "a"), ("b", "a"), ("far", "far")], 1)]
    #[case::own_rows_stay(&[("a", "a"), ("b", "b"), ("far", "far")], &[("a", "a"), ("b", "b"), ("far", "far")], 0)]
    fn only_broken_rows_change(
        #[case] fits: &[(&str, &str)],
        #[case] expected: &[(&str, &str)],
        #[case] changed: usize,
    ) {
        let (result, decided) = world().assign(fits);
        let result: Vec<_> = result.iter().map(|(a, b)| (&**a, &**b)).collect();
        assert_eq!(result, expected);
        assert_eq!(decided.len(), changed, "{decided:?}");
    }

    #[rstest]
    fn redundant_own_fits_are_only_suggested() {
        let world = world();
        let rows = rows();
        let sharing = Sharing {
            rows: &rows,
            labels: &world.labels,
            out_of_fold: &world.out_of_fold,
        };
        let fits = ["a", "b", "far"].map(|id| (id.into(), id.into())).into();
        assert_eq!(
            sharing.suggestions(&fits),
            [
                "note: a could reuse b: equal counts",
                "note: b could reuse a: equal counts",
            ]
        );
    }

    #[fixture]
    fn mistral() -> [&'static str; 7] {
        [
            "mistral-7b",
            "mistral-sp-v1",
            "mistral-sp-v2",
            "mistral-sp-v3",
            "mistral-sp-v7",
            "solar",
            "voyage-finance-2",
        ]
    }

    #[rstest]
    fn dependents_move_together_when_their_donor_gives_up_its_fit(mistral: [&'static str; 7]) {
        let inputs = testing::inputs(workspace::root());
        let rows = inputs.corpus.split("train");
        let design = training::Design::new(rows, &fit::RAW);
        let labels = mistral.iter().map(|id| &inputs.labels[*id]);
        let sharing = Sharing {
            rows,
            labels: &inputs.labels,
            out_of_fold: &training::out_of_fold_by_id(&design, labels),
        };
        let owner = |id: &str| {
            if id == "mistral-7b" {
                id
            } else {
                "mistral-sp-v1"
            }
            .to_owned()
        };
        let mut fits: Fits = mistral
            .iter()
            .map(|id| (id.to_string(), owner(id)))
            .collect();
        let before = fits.clone();
        assert!(sharing.assign(&mut fits).is_empty());
        assert_eq!(fits, before);
        fits.remove("mistral-sp-v1");
        assert_eq!(sharing.assign(&mut fits).len(), 6);
        assert!(fits.values().all(|donor| donor == "mistral-7b"), "{fits:?}");
    }
}
