using MinuteCounters;

var counters = new Aggregator();
counters.RecordAt("POST /files", Outcome.Success, 0, 120);
counters.RecordAt("POST /files", Outcome.Success, 1, 121);
counters.RecordAt("POST /files", Outcome.Failure, 0, 122);
foreach (var delta in counters.Finalize(180))
    Console.WriteLine($"{delta.Operation}: {delta.Succeeded} succeeded, {delta.Failed} failed, {delta.Warnings} warnings");
