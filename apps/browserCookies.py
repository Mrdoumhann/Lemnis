#!/usr/bin/env python3
"""YouTube's and Google's cookies from a browser, for the YouTube widget to
sign in as that browser is signed in. Only when asked, with the widget's
"Use <browser>'s sign-in".

Run: browserCookies.py <browser> <its folder>
  browser: brave, chrome, chromium (Chromium's kind) or firefox.
For Chromium's kind the keyring's password for its cookies comes on stdin (an
empty line if there is none). Prints a JSON list of
{name, value, domain, path, expires (Unix seconds, 0 for none), secure,
httpOnly, sameSite ('none' | 'lax' | 'strict' | '')}, or {"error": text}.
Reads copies of the browser's files: the browser may be open.
"""
import configparser
import ctypes
import ctypes.util
import glob
import hashlib
import json
import os
import shutil
import sqlite3
import sys
import tempfile

# Only these: the YouTube widget needs no other site's.
HOSTS = ('youtube.com', 'google.com')
CHROMIUM_EPOCH = 11644473600  # 1601 to 1970, in seconds
SAME_SITE = {-1: '', 0: 'none', 1: 'lax', 2: 'strict'}


def wanted(host):
    host = host.lstrip('.')
    return any(host == h or host.endswith('.' + h) for h in HOSTS)


def copy_db(path, folder):
    """A copy of a database, with what is not yet written into it."""
    target = os.path.join(folder, 'cookies.sqlite')
    shutil.copyfile(path, target)
    for end in ('-wal', '-shm'):
        if os.path.exists(path + end):
            shutil.copyfile(path + end, target + end)
    return target


def chromium_profile(root):
    """The profile last used, from Local State; else Default."""
    name = 'Default'
    try:
        with open(os.path.join(root, 'Local State'), encoding='utf-8') as f:
            name = json.load(f).get('profile', {}).get('last_used') or name
    except (OSError, ValueError):
        pass
    for candidate in (name, 'Default'):
        for rel in (('Network', 'Cookies'), ('Cookies',)):
            path = os.path.join(root, candidate, *rel)
            if os.path.isfile(path):
                return path
    return None


class Aes:
    """AES-128-CBC from OpenSSL's library, in this process: the key never goes
    on a command line, where other users could read it."""

    def __init__(self):
        name = ctypes.util.find_library('crypto')
        if not name:
            raise OSError('OpenSSL\'s libcrypto is needed to read them')
        lib = self.lib = ctypes.CDLL(name)
        lib.EVP_CIPHER_CTX_new.restype = ctypes.c_void_p
        lib.EVP_CIPHER_CTX_free.argtypes = [ctypes.c_void_p]
        lib.EVP_aes_128_cbc.restype = ctypes.c_void_p
        lib.EVP_DecryptInit_ex.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p,
                                           ctypes.c_char_p, ctypes.c_char_p]
        lib.EVP_DecryptUpdate.argtypes = [ctypes.c_void_p, ctypes.c_char_p,
                                          ctypes.POINTER(ctypes.c_int), ctypes.c_char_p,
                                          ctypes.c_int]
        lib.EVP_DecryptFinal_ex.argtypes = [ctypes.c_void_p, ctypes.c_char_p,
                                            ctypes.POINTER(ctypes.c_int)]

    def decrypt(self, key, iv, data):
        """The plain bytes, or None if they do not come out (a wrong key)."""
        lib = self.lib
        ctx = lib.EVP_CIPHER_CTX_new()
        if not ctx:
            return None
        try:
            out = ctypes.create_string_buffer(len(data) + 32)
            size, last = ctypes.c_int(0), ctypes.c_int(0)
            if (lib.EVP_DecryptInit_ex(ctx, lib.EVP_aes_128_cbc(), None, key, iv) != 1 or
                    lib.EVP_DecryptUpdate(ctx, out, ctypes.byref(size), data, len(data)) != 1):
                return None
            end = ctypes.cast(ctypes.addressof(out) + size.value, ctypes.c_char_p)
            if lib.EVP_DecryptFinal_ex(ctx, end, ctypes.byref(last)) != 1:
                return None
            return out.raw[:size.value + last.value]
        finally:
            lib.EVP_CIPHER_CTX_free(ctx)


def decrypt(aes, blob, keys, strip_hash):
    """Chromium on Linux: AES-128-CBC, 'v10' with a fixed password, 'v11' with
    the keyring's."""
    prefix = blob[:3]
    key = keys.get(prefix)
    if key is None:
        return None
    plain = aes.decrypt(key, b' ' * 16, blob[3:])
    if plain is None:
        return None
    # Since its 24th version, a value starts with the SHA-256 of its host.
    if strip_hash:
        plain = plain[32:]
    try:
        return plain.decode('utf-8')
    except UnicodeDecodeError:
        return None


def chromium(root, password):
    path = chromium_profile(root)
    if not path:
        return {'error': 'No cookies found for this browser'}
    aes = Aes()
    derive = lambda p: hashlib.pbkdf2_hmac('sha1', p, b'saltysalt', 1, 16)
    keys = {b'v10': derive(b'peanuts')}
    if password:
        keys[b'v11'] = derive(password.encode('utf-8'))
    with tempfile.TemporaryDirectory() as folder:
        db = sqlite3.connect(copy_db(path, folder))
        try:
            version = 0
            try:
                row = db.execute("SELECT value FROM meta WHERE key = 'version'").fetchone()
                version = int(row[0]) if row else 0
            except sqlite3.Error:
                pass
            rows = db.execute(
                'SELECT host_key, name, value, encrypted_value, path, expires_utc, '
                'is_secure, is_httponly, samesite FROM cookies').fetchall()
        finally:
            db.close()
    cookies = []
    undecided = 0
    for host, name, value, encrypted, cpath, expires, secure, http_only, same in rows:
        if not wanted(host):
            continue
        if encrypted:
            value = decrypt(aes, bytes(encrypted), keys, version >= 24)
            if value is None:
                undecided += 1
                continue
        cookies.append({
            'name': name, 'value': value, 'domain': host, 'path': cpath or '/',
            'expires': max(int(expires / 1000000 - CHROMIUM_EPOCH), 0) if expires else 0,
            'secure': bool(secure), 'httpOnly': bool(http_only),
            'sameSite': SAME_SITE.get(same, ''),
        })
    if not cookies and undecided:
        return {'error': 'The keyring did not open these cookies'}
    return cookies


def firefox_profiles(root):
    """Its profiles, the default first, then by when their cookies changed."""
    found = []
    ini = configparser.ConfigParser()
    try:
        ini.read(os.path.join(root, 'profiles.ini'))
    except configparser.Error:
        pass
    default = None
    for section in ini.sections():
        if section.startswith('Install') and ini[section].get('Default'):
            default = ini[section]['Default']
    paths = glob.glob(os.path.join(root, '*', 'cookies.sqlite'))
    paths.sort(key=os.path.getmtime, reverse=True)
    if default:
        first = os.path.join(root, default, 'cookies.sqlite')
        if os.path.isfile(first):
            found.append(first)
    found += [p for p in paths if p not in found]
    return found


def firefox(root):
    profiles = firefox_profiles(root)
    if not profiles:
        return {'error': 'No cookies found for Firefox'}
    with tempfile.TemporaryDirectory() as folder:
        db = sqlite3.connect(copy_db(profiles[0], folder))
        try:
            rows = db.execute(
                'SELECT host, name, value, path, expiry, isSecure, isHttpOnly, sameSite '
                'FROM moz_cookies').fetchall()
        finally:
            db.close()
    same_site = {0: 'none', 1: 'lax', 2: 'strict'}
    cookies = []
    for host, name, value, cpath, expiry, secure, http_only, same in rows:
        if not wanted(host):
            continue
        # Firefox keeps some expiries in milliseconds.
        if expiry and expiry > 10 ** 11:
            expiry //= 1000
        cookies.append({
            'name': name, 'value': value, 'domain': host, 'path': cpath or '/',
            'expires': int(expiry or 0), 'secure': bool(secure),
            'httpOnly': bool(http_only), 'sameSite': same_site.get(same, ''),
        })
    return cookies


def main():
    if len(sys.argv) != 3:
        print(json.dumps({'error': 'usage: browserCookies.py <browser> <folder>'}))
        return
    browser, root = sys.argv[1], sys.argv[2]
    try:
        if browser == 'firefox':
            result = firefox(root)
        elif browser in ('brave', 'chrome', 'chromium'):
            result = chromium(root, sys.stdin.readline().rstrip('\n'))
        else:
            result = {'error': f'Unknown browser {browser}'}
    except (OSError, sqlite3.Error) as e:
        result = {'error': f'Could not read the cookies: {e}'}
    print(json.dumps(result))


if __name__ == '__main__':
    main()
