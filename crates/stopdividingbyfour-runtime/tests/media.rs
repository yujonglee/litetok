use std::fmt::{Debug, Display};
use std::str::FromStr;

use stopdividingbyfour_runtime::{AudioCounter, Error, ImageCounter, VideoCounter};

#[test]
fn documented_counters_round_trip_by_name() {
    fn check<C: Debug + Display + PartialEq + FromStr<Err = Error>>(
        counter: C,
        kind: &str,
        name: &str,
    ) {
        assert_eq!(counter.to_string(), name);
        assert_eq!(format!("{counter:?}"), format!("{kind}({name:?})"));
        assert_eq!(name.parse::<C>(), Ok(counter));
    }

    check(
        ImageCounter::from_model("gpt-4o").unwrap(),
        "ImageCounter",
        "openai-tile-85-170",
    );
    check(
        AudioCounter::from_model("gemini-2.5-flash").unwrap(),
        "AudioCounter",
        "gemini-audio-32tps",
    );
    check(
        VideoCounter::from_model("gemini-2.5-flash").unwrap(),
        "VideoCounter",
        "gemini-video-2",
    );
}

#[test]
fn unknown_specs_keep_their_modality() {
    let name = "missing";
    assert_eq!(
        name.parse::<ImageCounter>(),
        Err(Error::UnknownImageSpec { name: name.into() })
    );
    assert_eq!(
        name.parse::<AudioCounter>(),
        Err(Error::UnknownAudioSpec { name: name.into() })
    );
    assert_eq!(
        name.parse::<VideoCounter>(),
        Err(Error::UnknownVideoSpec { name: name.into() })
    );
}
