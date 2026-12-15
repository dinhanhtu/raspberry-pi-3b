package us.ninosh.pidash;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import android.webkit.PermissionRequest;
import android.webkit.WebChromeClient;

import java.util.function.Supplier;

/** The calibrate page records a chirp from the phone's microphone: grant it to the Pi's own page, and only to it. */
final class Mic extends WebChromeClient {
    static final int REQUEST_CODE = 1;
    private static final String[] AUDIO = {PermissionRequest.RESOURCE_AUDIO_CAPTURE};

    private final Activity activity;
    private final Supplier<String> origin; // the address the page stands on, or null
    private PermissionRequest pending; // a request waiting on the system's own microphone prompt

    Mic(Activity activity, Supplier<String> origin) {
        this.activity = activity;
        this.origin = origin;
    }

    @Override
    public void onPermissionRequest(PermissionRequest request) {
        boolean audio = false;
        for (String r : request.getResources()) audio |= PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(r);
        String own = origin.get();
        if (!audio || own == null || !Addresses.sameOrigin(own, request.getOrigin().toString())) {
            request.deny();
        } else if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            request.grant(AUDIO);
        } else {
            pending = request;
            activity.requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, REQUEST_CODE);
        }
    }

    @Override
    public void onPermissionRequestCanceled(PermissionRequest request) {
        if (pending == request) pending = null;
    }

    /** The system's microphone prompt was answered. */
    void answered(boolean granted) {
        PermissionRequest asked = pending;
        pending = null;
        if (asked == null) return;
        if (granted) asked.grant(AUDIO);
        else asked.deny();
    }
}
