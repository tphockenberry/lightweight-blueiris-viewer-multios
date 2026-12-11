import json
import unittest
from unittest.mock import Mock, patch
from viewer import (DEFAULTS, CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT, saved_password,
                    remember_password, forget_password)

class CredentialTests(unittest.TestCase):
    def setUp(self):
        self.config = dict(DEFAULTS, url="https://example.test/bi/", username="viewer")
        self.backend = Mock()
        self.backend.get_password.return_value = None
        self.patcher = patch("viewer.credential_backend", return_value=self.backend)
        self.patcher.start()
        self.addCleanup(self.patcher.stop)

    def test_missing_and_disabled(self):
        self.assertIsNone(saved_password(self.config))
        self.backend.get_password.reset_mock()
        self.assertIsNone(saved_password(dict(self.config, remember_credentials=False)))
        self.backend.get_password.assert_not_called()

    def test_roundtrip_and_identity(self):
        remember_password(self.config, "secret")
        service, account, payload = self.backend.set_password.call_args.args
        self.assertEqual((service, account), (CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT))
        self.backend.get_password.return_value = payload
        self.assertEqual(saved_password(self.config), "secret")
        self.assertIsNone(saved_password(dict(self.config, username="other")))
        self.assertIsNone(saved_password(dict(self.config, url="https://different.test/")))
        self.assertEqual(saved_password(dict(self.config, url="https://example.test/bi")), "secret")

    def test_empty_password_and_forget(self):
        remember_password(self.config, "")
        self.backend.get_password.return_value = self.backend.set_password.call_args.args[2]
        self.assertEqual(saved_password(self.config), "")
        forget_password()
        self.backend.delete_password.assert_called_once_with(CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT)
        self.backend.get_password.return_value = None
        self.assertIsNone(saved_password(self.config))

    def test_unavailable_and_malformed(self):
        self.backend.get_password.side_effect = RuntimeError("Vault unavailable")
        with self.assertRaises(RuntimeError):
            saved_password(self.config)
        self.backend.get_password.side_effect = None
        self.backend.get_password.return_value = json.dumps({"url": self.config["url"], "username": "viewer", "password": 123})
        self.assertIsNone(saved_password(self.config))

if __name__ == "__main__":
    unittest.main()
