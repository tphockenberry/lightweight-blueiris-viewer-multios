import io
import json
import unittest
from unittest.mock import patch
from viewer import (Client, History, cameras_from, check_jpeg, mjpeg_frames, server_url, is_night,
                    image_for_display, read_bounded, load_config, save_config)
from pathlib import Path
from tempfile import TemporaryDirectory
import threading
from PIL import Image

JPEG = b"\xff\xd8abc\xff\xd9"

class CoreTests(unittest.TestCase):
    def test_url(self):
        self.assertEqual(server_url("https://example.test/blueiris"),"https://example.test/blueiris/")
        for value in ("file:///tmp/a","http://a:b@x/","http://x/?foo=1","http://x/#frag"):
            with self.assertRaises(ValueError):
                server_url(value)

    def test_camera_groups(self):
        cameras,aspect = cameras_from([{"group":["a","a","b"],"width":100,"height":50,"rects":[[0,0,50,50],[0,0,50,50],[50,0,100,50]]},{"optionValue":"a","optionDisplay":"Front"}])
        self.assertEqual([c["id"] for c in cameras],["a","b"])
        self.assertEqual(cameras[0]["name"],"Front")
        self.assertEqual(cameras[1]["rect"],(.5,0,.5,1))
        self.assertEqual(aspect,2)

    def test_replay(self):
        h = History(14,10)
        h.add("a",1,JPEG); h.add("b",2,JPEG); h.add("a",3,JPEG)
        self.assertIsNone(h.at("a",2))
        self.assertEqual(h.at("b",2),(2,JPEG))
        self.assertEqual(h.size,14)
        h.prune(15)
        self.assertEqual(h.size,0)

    def test_jpeg_limit(self):
        self.assertEqual(check_jpeg(JPEG),JPEG)
        with self.assertRaises(ValueError):
            check_jpeg(b"bad")
        with self.assertRaises(ValueError):
            read_bounded(io.BytesIO(b"12345"),4)

    def test_mjpeg(self):
        packet = b"--boundary\r\nContent-Type: image/jpeg\r\nContent-Length: 7\r\n\r\n"+JPEG+b"\r\n"
        stream = mjpeg_frames(io.BytesIO(packet*2),threading.Event())
        self.assertEqual(next(stream),JPEG)
        self.assertEqual(next(stream),JPEG)
        with self.assertRaises(EOFError):
            next(stream)
        bad = mjpeg_frames(io.BytesIO(b"--b\r\nContent-Length: 999999999\r\n\r\n"),threading.Event())
        with self.assertRaises(ValueError):
            next(bad)

    def test_challenge(self):
        c = Client("http://example.test","user","pass")
        with patch.object(c,"json",side_effect=[{"session":"abc"},{"result":"success"}]) as request:
            c.login()
            import hashlib
            self.assertEqual(request.call_args_list[1].args[0],{"cmd":"login","session":"abc","response":hashlib.md5(b"user:abc:pass",usedforsecurity=False).hexdigest()})
        self.assertEqual(c.session,"abc")
        c.close()
        self.assertEqual(c.password,"")
        self.assertEqual(c.session,"")

    def test_night(self):
        self.assertTrue(is_night("23:00","20:00","06:00"))
        self.assertFalse(is_night("12:00","20:00","06:00"))
        self.assertFalse(is_night("20:00","20:00","20:00"))

    def test_image(self):
        data = io.BytesIO()
        Image.new("RGB",(100,50),(100,120,140)).save(data,format="JPEG")
        result = image_for_display(data.getvalue(),(20,20),False,100,100)
        self.assertEqual(result.size,(20,10))
        self.assertEqual(result.getpixel((0,0))[1:],(0,0))

    def test_preferences_exclude_password(self):
        with TemporaryDirectory() as td, patch("viewer.config_path",return_value=Path(td)/"settings.json"):
            c = load_config()
            c["password"] = "never save"
            c["username"] = "viewer"
            save_config(c)
            self.assertNotIn("password",json.loads((Path(td)/"settings.json").read_text()))
            self.assertEqual(load_config()["username"],"viewer")

if __name__ == "__main__":
    unittest.main()
