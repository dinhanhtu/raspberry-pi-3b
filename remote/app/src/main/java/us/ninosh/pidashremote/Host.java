package us.ninosh.pidashremote;

import android.content.Context;

/** What a tab needs from the activity. */
interface Host {
    Context context();

    Remote remote();

    /** Looks at one answer. True when it was OK (any banner about connection trouble goes); otherwise the failure is shown. */
    boolean check(Reply reply);
}
