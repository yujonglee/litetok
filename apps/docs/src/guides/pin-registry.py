from pathlib import Path
from stopdividingbyfour import Estimator, Registry

# Save once during the build.
path = Path("registry.json")
path.write_text(Registry.fetch().json, encoding="utf-8")

# Load at startup, even offline.
registry = Registry.from_json(path.read_text(encoding="utf-8"))
estimator = Estimator(registry=registry)
print(estimator.registry_version)
