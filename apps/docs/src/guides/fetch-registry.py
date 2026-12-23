from stopdividingbyfour import Estimator

estimator = Estimator.fetch()
if estimator.registry_error:
    print("Using bundled data:", estimator.registry_error)
print(estimator.registry_version)
print(estimator.count_estimate("gpt-4o", "Hello, world!"))
