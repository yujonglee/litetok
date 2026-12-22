from stopdividingbyfour import Estimator

estimator = Estimator.fetch()

if estimator.registry_error:
    print(f"Using the built-in data: {estimator.registry_error}")
print(estimator.registry_version)
