import io.github.gabrielrelvas.minutecounters.Aggregator;
import io.github.gabrielrelvas.minutecounters.MinuteDelta;
import io.github.gabrielrelvas.minutecounters.Outcome;

/** Compile against the built jar; timestamps are synthetic Unix seconds. */
public final class AggregateExample {
    private AggregateExample() { }

    public static void main(String[] args) {
        Aggregator counters = new Aggregator();
        counters.recordAt("POST /files", Outcome.SUCCESS, 0, 120);
        counters.recordAt("POST /files", Outcome.SUCCESS, 1, 121);
        counters.recordAt("POST /files", Outcome.FAILURE, 0, 122);
        MinuteDelta minute = counters.finalize(180).get(0);
        if (minute.succeeded() != 2 || minute.failed() != 1 || minute.warnings() != 1) {
            throw new IllegalStateException("Unexpected example result");
        }
        System.out.println("Operations: " + (minute.succeeded() + minute.failed()));
        System.out.println("Succeeded: " + minute.succeeded());
        System.out.println("Failed: " + minute.failed());
        System.out.println("Warnings: " + minute.warnings());
    }
}
