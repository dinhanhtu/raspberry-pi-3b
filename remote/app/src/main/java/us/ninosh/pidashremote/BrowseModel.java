package us.ninosh.pidashremote;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** GET /native/browse and /native/search: one level of the library, or the files a search found. */
final class BrowseModel {
    static final class Item {
        final String path;
        final String title;
        final String sub;
        final boolean dir;

        private Item(String path, String title, String sub, boolean dir) {
            this.path = path;
            this.title = title;
            this.sub = sub;
            this.dir = dir;
        }
    }

    final String path;
    /** The level above: "" is the top, null means this is the top. */
    final String parent;
    final List<Item> items = new ArrayList<>();

    BrowseModel(JSONObject v) {
        path = Json.str(v, "path");
        parent = Json.strOrNull(v, "parent");
        for (JSONObject d : Json.objects(v, "directories")) {
            String p = Json.str(d, "path");
            items.add(new Item(p, Fmt.firstNonEmpty(Json.str(d, "name"), p), "", true));
        }
        for (JSONObject f : Json.objects(v, "files")) {
            String p = Json.str(f, "path");
            String title = Json.str(f, "title");
            if (title.isEmpty()) title = Fmt.firstNonEmpty(Json.str(f, "name"), Fmt.stem(p));
            items.add(new Item(p, title, Fmt.sub(Json.str(f, "artist"), Json.num(f, "time", 0)), false));
        }
    }
}
