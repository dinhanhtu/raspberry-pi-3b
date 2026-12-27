package us.ninosh.pidashremote;

import java.io.IOException;
import java.net.ConnectException;
import java.net.SocketTimeoutException;
import java.net.UnknownHostException;
import javax.net.ssl.SSLException;

/** Turns a transport failure into words a person can act on; the stack's own messages name internal classes. */
final class Net {
    private Net() {}

    static String describe(IOException e) {
        if (e instanceof UnknownHostException) return "the host name was not found";
        if (e instanceof SocketTimeoutException) return "no answer in time";
        if (e instanceof ConnectException) return "connection refused, is the dashboard running?";
        if (e instanceof SSLException) return "secure connection failed";
        return "no valid answer";
    }
}
