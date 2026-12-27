package us.ninosh.pidashremote;

import android.os.Handler;
import android.os.Looper;

import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Runs requests off the main thread and hands the answers back on it. Writes share one thread, so two edits of the
 * same control arrive in the order they were made; reads use their own so a slow write never stalls a refresh.
 */
final class Remote {
    interface Done {
        void done(Reply reply);
    }

    private static final ExecutorService WRITES = Executors.newSingleThreadExecutor(Remote::daemon);
    private static final ExecutorService SLOW = Executors.newSingleThreadExecutor(Remote::daemon);
    private static final ExecutorService READS = Executors.newFixedThreadPool(3, Remote::daemon);

    private final PiApi api;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Runnable onUnauthorized;
    private volatile boolean dead;

    Remote(PiApi api, Runnable onUnauthorized) {
        this.api = api;
        this.onUnauthorized = onUnauthorized;
    }

    private static Thread daemon(Runnable r) {
        Thread t = new Thread(r, "pidash-remote");
        t.setDaemon(true);
        return t;
    }

    void read(String path, Done done) {
        submit(READS, () -> api.get(path), done);
    }

    void image(String path, Done done) {
        submit(READS, () -> api.image(path), done);
    }

    void write(String path, Done done, String... pairs) {
        submit(WRITES, () -> api.post(path, pairs), done);
    }

    /** A write that may run for tens of seconds, kept off the thread the quick ones share. */
    void writeSlow(String path, Done done, String... pairs) {
        submit(SLOW, () -> api.post(path, pairs), done);
    }

    /** After this, no answer reaches its caller: the connection it belonged to is replaced. */
    void close() {
        dead = true;
    }

    private void submit(ExecutorService pool, java.util.function.Supplier<Reply> call, Done done) {
        pool.execute(() -> {
            if (dead) return;
            Reply reply = call.get();
            main.post(() -> deliver(reply, done));
        });
    }

    private void deliver(Reply reply, Done done) {
        if (dead) return;
        if (reply.kind == Reply.Kind.UNAUTHORIZED) {
            dead = true;
            onUnauthorized.run();
            return;
        }
        done.done(reply);
    }
}
