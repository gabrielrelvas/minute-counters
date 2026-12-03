from minute_counters import Aggregator, Outcome

counters = Aggregator()
counters.record_at("POST /files", Outcome.SUCCESS, 0, 120)
counters.record_at("POST /files", Outcome.SUCCESS, 1, 121)
counters.record_at("POST /files", Outcome.FAILURE, 0, 122)
for delta in counters.finalize(180):
    print(delta)
