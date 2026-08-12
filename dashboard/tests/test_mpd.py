"""MPD client tests — protocol framing and reply parsing."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from api import mpd  # noqa: E402
from stub_mpd import StubMPD  # noqa: E402

PLAYING = [
    "volume: 73",
    "repeat: 0",
    "random: 1",
    "single: 0",
    "consume: 0",
    "state: play",
    "song: 2",
    "playlistlength: 9",
    "elapsed: 41.500",
    "duration: 245.000",
    "bitrate: 987",
    "audio: 44100:16:2",
]

CURRENTSONG = [
    "file: Bob Welch/03 - Heart Of Stone.flac",
    "Title: Heart Of Stone",
    "Artist: Bob Welch",
    "Album: Best Of",
    "Date: 1981",
    "Track: 3",
]


class MPDTestCase(unittest.TestCase):
    def serve(self, replies, greeting="OK MPD 0.23.15"):
        stub = StubMPD(replies, greeting=greeting)
        self.addCleanup(stub.close)
        patched = mpd.PORT
        mpd.PORT = stub.port
        self.addCleanup(setattr, mpd, "PORT", patched)
        return stub


class TestPlayer(MPDTestCase):
    def test_maps_status_and_track(self):
        self.serve({"status": PLAYING, "currentsong": CURRENTSONG})
        p = mpd.player()

        self.assertEqual(p["state"], "play")
        self.assertEqual(p["volume"], 73)
        self.assertTrue(p["random"])
        self.assertFalse(p["repeat"])
        self.assertAlmostEqual(p["elapsed"], 41.5)
        self.assertAlmostEqual(p["duration"], 245.0)
        self.assertEqual(p["song_pos"], 2)
        self.assertEqual(p["playlist_length"], 9)
        self.assertEqual(p["track"]["title"], "Heart Of Stone")
        self.assertEqual(p["track"]["artist"], "Bob Welch")

    def test_untagged_track_falls_back_to_basename(self):
        self.serve({"status": PLAYING, "currentsong": ["file: dir/sub/09 - untitled.flac"]})
        self.assertEqual(mpd.player()["track"]["title"], "09 - untitled.flac")

    def test_stopped_player_has_no_negative_defaults(self):
        self.serve({"status": ["state: stop", "playlistlength: 0"], "currentsong": []})
        p = mpd.player()
        self.assertEqual(p["state"], "stop")
        self.assertEqual(p["elapsed"], 0.0)
        self.assertEqual(p["duration"], 0.0)
        self.assertEqual(p["volume"], -1)  # MPD omits volume when no mixer

    def test_surfaces_decoder_error(self):
        self.serve({"status": ["state: stop", 'error: Failed to decode "x.flac"'], "currentsong": []})
        self.assertIn("Failed to decode", mpd.player()["error"])


class TestQueue(MPDTestCase):
    def test_groups_songs_on_file_boundary(self):
        self.serve({
            "status": ["state: play", "song: 0", "playlistlength: 3"],
            "playlistinfo": [
                "file: a/one.flac", "Title: One", "Artist: A", "Time: 100", "Pos: 0",
                "file: a/two.flac", "Title: Two", "Artist: A", "Time: 200", "Pos: 1",
                "file: b/three.flac", "Pos: 2",
            ],
        })
        q = mpd.queue()

        self.assertEqual(len(q), 3)
        self.assertEqual([s["pos"] for s in q], [0, 1, 2])
        self.assertEqual(q[1], {"file": "a/two.flac", "title": "Two", "artist": "A",
                                "pos": 1, "time": 200})
        # Untagged entries still get a display name and never leak into the previous song.
        self.assertEqual(q[2]["title"], "three.flac")
        self.assertEqual(q[2]["artist"], "")

    def test_empty_queue_never_asks_for_a_range(self):
        stub = self.serve({"status": ["state: stop", "playlistlength: 0"]})
        self.assertEqual(mpd.queue(), [])
        self.assertNotIn("playlistinfo", " ".join(stub.commands()))

    def test_requests_a_window_instead_of_the_whole_queue(self):
        stub = self.serve({
            "status": ["state: play", "song: 500", "playlistlength: 856"],
            "playlistinfo": [],
        })
        mpd.queue(limit=200, context=20)
        # 856 entries must not cross the wire to render 200 of them.
        self.assertIn("playlistinfo 480:680", stub.commands())

    def test_window_clamps_at_both_ends(self):
        for song, length, expected in (
            (0, 856, "playlistinfo 0:200"),      # start of a long queue
            (5, 856, "playlistinfo 0:200"),      # context would go negative
            (850, 856, "playlistinfo 656:856"),  # end: full window, clamped
            (2, 10, "playlistinfo 0:10"),        # queue shorter than the window
        ):
            with self.subTest(song=song, length=length):
                stub = self.serve({
                    "status": [f"song: {song}", f"playlistlength: {length}"],
                    "playlistinfo": [],
                })
                mpd.queue(limit=200, context=20)
                self.assertIn(expected, stub.commands())

    def test_survives_latin1_tags(self):
        """A 0xC1 byte used to raise UnicodeDecodeError and kill the connection."""
        self.serve({
            "status": ["state: play", "song: 0", "playlistlength: 2"],
            "playlistinfo": [
                b"file: Bj\xc1rk/01 - Jo\xc1ga.mp3",
                b"Artist: Bj\xc1rk",
                "Pos: 0",
                "file: ok/clean.flac",
                "Title: Clean",
                "Pos: 1",
            ],
        })
        q = mpd.queue()

        self.assertEqual(len(q), 2)
        self.assertIn("\ufffd", q[0]["artist"])       # mangled, not fatal
        self.assertEqual(q[1]["title"], "Clean")      # later entries still parse

    def test_player_survives_latin1_tags(self):
        self.serve({
            "status": ["state: play", "volume: 50"],
            "currentsong": [b"file: x.mp3", b"Title: Caf\xe9 del Mar", "Artist: Energy 52"],
        })
        p = mpd.player()
        self.assertEqual(p["state"], "play")
        self.assertEqual(p["track"]["artist"], "Energy 52")


LSINFO_ROOT = [
    "directory: Compilations",
    "Last-Modified: 2026-01-02T03:04:05Z",
    "directory: Bob Welch - Best Of -",
    "Last-Modified: 2026-02-02T03:04:05Z",
    "playlist: saved-mix",
    "Last-Modified: 2026-03-02T03:04:05Z",
    "file: loose-track.flac",
    "Title: Loose",
    "Artist: Nobody",
    "Time: 210",
]


class TestBrowse(MPDTestCase):
    def test_splits_directories_from_files(self):
        self.serve({"lsinfo": LSINFO_ROOT})
        data = mpd.browse("")

        self.assertEqual([d["name"] for d in data["directories"]],
                         ["Bob Welch - Best Of -", "Compilations"])  # sorted
        self.assertEqual(len(data["files"]), 1)
        self.assertEqual(data["files"][0]["title"], "Loose")
        self.assertEqual(data["files"][0]["time"], 210)

    def test_directory_metadata_does_not_leak_onto_a_file(self):
        """Last-Modified after `directory:` must not overwrite the previous track."""
        self.serve({"lsinfo": [
            "file: a.flac", "Title: Real", "Time: 100",
            "directory: Sub", "Last-Modified: 2026-01-01T00:00:00Z",
        ]})
        data = mpd.browse("")
        self.assertEqual(data["files"][0]["title"], "Real")
        self.assertEqual(data["files"][0]["time"], 100)

    def test_playlist_entries_are_ignored(self):
        self.serve({"lsinfo": LSINFO_ROOT})
        data = mpd.browse("")
        names = [f["name"] for f in data["files"]] + [d["name"] for d in data["directories"]]
        self.assertNotIn("saved-mix", names)

    def test_root_has_no_parent_but_a_subfolder_does(self):
        self.serve({"lsinfo": []})
        self.assertIsNone(mpd.browse("")["parent"])
        self.assertEqual(mpd.browse("Compilations")["parent"], "")
        self.assertEqual(mpd.browse("a/b/c")["parent"], "a/b")

    def test_root_listing_sends_bare_lsinfo(self):
        stub = self.serve({"lsinfo": []})
        mpd.browse("")
        self.assertEqual(stub.commands(), ["lsinfo"])

    def test_paths_with_spaces_are_quoted(self):
        stub = self.serve({"lsinfo": []})
        mpd.browse("Bob Welch - Best Of -")
        self.assertEqual(stub.commands(), ['lsinfo "Bob Welch - Best Of -"'])

    def test_rejects_traversal(self):
        stub = self.serve({"lsinfo": []})
        for bad in ("../etc", "a/../../b", ".."):
            with self.assertRaises(mpd.MPDError):
                mpd.browse(bad)
        self.assertEqual(stub.commands(), [])

    def test_leading_slash_is_normalised_away(self):
        stub = self.serve({"lsinfo": []})
        mpd.browse("/Compilations/")
        self.assertEqual(stub.commands(), ["lsinfo Compilations"])


class TestAdd(MPDTestCase):
    def test_append_does_not_touch_the_queue_or_playback(self):
        stub = self.serve({"status": ["state: play"], "currentsong": []})
        mpd.add("Compilations")
        cmds = stub.commands()
        self.assertIn("add Compilations", cmds)
        self.assertNotIn("clear", cmds)
        self.assertNotIn("play", cmds)

    def test_replace_clears_then_plays_in_order(self):
        stub = self.serve({"status": ["state: play"], "currentsong": []})
        mpd.add("Compilations", replace=True)
        cmds = stub.commands()
        self.assertEqual(cmds[:3], ["clear", "add Compilations", "play"])

    def test_empty_path_means_whole_library(self):
        stub = self.serve({"status": ["state: stop"], "currentsong": []})
        mpd.add("", replace=True)
        self.assertEqual(stub.commands()[:3], ["clear", "add /", "play"])

    def test_load_library_is_a_replace_of_everything(self):
        stub = self.serve({"status": ["state: stop"], "currentsong": []})
        mpd.load_library()
        self.assertEqual(stub.commands()[:3], ["clear", "add /", "play"])

    def test_rejects_traversal(self):
        stub = self.serve({})
        with self.assertRaises(mpd.MPDError):
            mpd.add("../../etc/passwd")
        self.assertEqual(stub.commands(), [])


class TestCommands(MPDTestCase):
    def test_toggle_pauses_while_playing(self):
        stub = self.serve({"status": ["state: play"], "currentsong": []})
        mpd.simple("toggle")
        self.assertIn("pause 1", stub.commands())

    def test_toggle_resumes_while_paused(self):
        stub = self.serve({"status": ["state: pause"], "currentsong": []})
        mpd.simple("toggle")
        self.assertIn("pause 0", stub.commands())

    def test_toggle_starts_from_stopped(self):
        stub = self.serve({"status": ["state: stop"], "currentsong": []})
        mpd.simple("toggle")
        self.assertIn("play", stub.commands())
        self.assertNotIn("pause 1", stub.commands())

    def test_rejects_command_outside_allowlist(self):
        stub = self.serve({})
        for bad in ("kill", "password hunter2", "next; kill", ""):
            with self.assertRaises(mpd.MPDError):
                mpd.simple(bad)
        self.assertEqual(stub.commands(), [])  # nothing reached the socket

    def test_volume_is_clamped(self):
        stub = self.serve({})
        self.assertEqual(mpd.set_volume(250), 100)
        self.assertEqual(mpd.set_volume(-9), 0)
        self.assertEqual(stub.commands(), ["setvol 100", "setvol 0"])


class TestProtocol(MPDTestCase):
    def test_ack_becomes_error(self):
        self.serve({"status": "ACK [50@0] {play} No such song"})
        with self.assertRaises(mpd.MPDError) as ctx:
            mpd.player()
        self.assertIn("No such song", str(ctx.exception))

    def test_rejects_bad_greeting(self):
        self.serve({}, greeting="HTTP/1.1 200 OK")
        with self.assertRaises(mpd.MPDError):
            mpd.player()

    def test_quotes_arguments_with_spaces(self):
        stub = self.serve({})
        with mpd._Conn() as c:
            c.command("add", 'Bob Welch/03 - "Heart".flac')
        self.assertEqual(stub.commands(), ['add "Bob Welch/03 - \\"Heart\\".flac"'])

    def test_values_containing_colons_survive(self):
        self.serve({"status": ["state: play", "audio: 44100:16:2"], "currentsong": []})
        self.assertEqual(mpd.player()["audio"], "44100:16:2")

    def test_refused_connection_raises_oserror(self):
        stub = StubMPD({})
        port = stub.port
        stub.close()
        patched, mpd.PORT = mpd.PORT, port
        self.addCleanup(setattr, mpd, "PORT", patched)
        with self.assertRaises(OSError):
            mpd.player()


if __name__ == "__main__":
    unittest.main()
