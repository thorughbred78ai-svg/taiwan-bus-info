#!/usr/bin/env python3
"""Generate a VAPID (RFC 8292) EC P-256 key pair for Web Push.

The private key is written only to a mode-600 PEM file outside the repo
(default: ~/.config/taiwan-open/vapid/<app>.private.pem) and is never
printed. Only the public key (base64url, 65-byte uncompressed point) and
file paths are shown. Refuses to overwrite existing keys.

Usage:
    python3 scripts/generate-vapid-keys.py [--app NAME] [--out-dir DIR]
                                           [--subject mailto:you@example.com]

Requires the `openssl` CLI. This only creates keys; it does not send push
notifications. Delivery additionally needs a sender implementing
RFC 8291 (message encryption) + RFC 8292 (VAPID JWT) and an HTTPS
(or localhost) origin. See docs/VAPID.md.
"""
import argparse
import base64
import os
import subprocess
import sys
from pathlib import Path


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--app", default="taiwan-bus-info",
                    help="application name used in file names")
    ap.add_argument("--out-dir",
                    default=str(Path.home() / ".config/taiwan-open/vapid"),
                    help="directory for key files (outside the repo)")
    ap.add_argument("--subject", default="mailto:CHANGE_ME@example.com",
                    help="VAPID subject: mailto: or https: URL of the operator")
    args = ap.parse_args()

    out = Path(args.out_dir).expanduser()
    priv = out / f"{args.app}.private.pem"
    env = out / f"{args.app}.env"
    for p in (priv, env):
        if p.exists():
            print(f"refusing to overwrite existing {p}", file=sys.stderr)
            print("Move it aside first if you really want new keys; "
                  "rotating keys invalidates existing subscriptions.",
                  file=sys.stderr)
            return 1
    out.mkdir(parents=True, exist_ok=True)
    os.chmod(out, 0o700)

    # Private key: openssl writes it; umask keeps it mode 600 from birth.
    old_umask = os.umask(0o077)
    try:
        subprocess.run(
            ["openssl", "ecparam", "-genkey", "-name", "prime256v1",
             "-noout", "-out", str(priv)],
            check=True, capture_output=True, text=True)
    except FileNotFoundError:
        print("openssl CLI not found; install openssl first", file=sys.stderr)
        return 1
    except subprocess.CalledProcessError as e:
        print(f"openssl key generation failed: {e.stderr.strip()}",
              file=sys.stderr)
        return 1
    finally:
        os.umask(old_umask)
    os.chmod(priv, 0o600)

    # Public key: DER SubjectPublicKeyInfo ends with the 65-byte
    # uncompressed EC point (0x04 || X || Y), which is exactly the
    # applicationServerKey browsers expect, base64url-encoded.
    der = subprocess.run(
        ["openssl", "ec", "-in", str(priv), "-pubout", "-outform", "DER"],
        check=True, capture_output=True).stdout
    point = der[-65:]
    if len(point) != 65 or point[0] != 0x04:
        print("unexpected public key format from openssl", file=sys.stderr)
        return 1
    public_key = b64url(point)

    env.write_text(
        "# VAPID configuration. The private key itself is NOT in this file;\n"
        "# it stays in the mode-600 PEM below, on the sender host only.\n"
        "# Never commit the PEM or paste it into chat/issues.\n"
        f"VAPID_PUBLIC_KEY={public_key}\n"
        f"VAPID_PRIVATE_KEY_FILE={priv}\n"
        f"VAPID_SUBJECT={args.subject}\n",
        encoding="utf-8")
    os.chmod(env, 0o600)

    print(f"private key (mode 600, never share): {priv}")
    print(f"env file    (mode 600):              {env}")
    print(f"VAPID_PUBLIC_KEY={public_key}")
    if "CHANGE_ME" in args.subject:
        print("NOTE: edit VAPID_SUBJECT in the env file to a real "
              "mailto:/https: contact before deploying a sender.")
    print("Next: point the service at the env file (public key only is "
          "read by this app) and restart it; see docs/VAPID.md. "
          "No push is sent until a sender is deployed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
