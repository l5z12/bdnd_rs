# Baidu Netdisk Desktop Client API Reference

- **Client Version:** `8.11.2.101` (Windows x64) / Upload SDK `1.2.1.212` / Kernel P2SP `3.0.20.234`
- **Reference Artifacts (SHA-256):**
  - `BaiduNetdisk_8.11.2.101_x64.exe` `99d79584140bd3a4944d3506e3a7a87ddd7d206887e5569a1b0cf94e7c9fab91`
  - `browserengine.dll` `6e7e17d2347e7a732fea93b39ed6d174858bee4bb464afc0fc7256bc079a089f`
  - `bnusdk.dll` `0b7b5f1033877c06ba4651ec2988528ddda0c0c5c272d49178a555f20bebb6b0`
  - `kernel.dll` `40eb35fca9316fa2e24aacf18177747295d48b01f852aea9372e2ede13e1c5d6`
  - `logonbd.dll` `4177589365db3372b00cf3e087f01c2b570d847c317d49f7495dbaa2883fbea3`
  - `AppUtil.dll` `088d1b063293b4e890b582e3dadbd288198d856e6a7691629194e57f478a78e8`

---

## 1. Base Hosts & App IDs

### 1.1 Base URLs

| Service | Base URL |
|---|---|
| Netdisk API | `https://pan.baidu.com/` |
| PCS Transfer (`locatedownload`, `locateupload`, `download`, `superfile2`) | `https://d.pcs.baidu.com/` |
| PCS Batch Download (`batchdownload`) | `https://pcs.baidu.com/` |
| Thumbnails | `https://pcsdata.baidu.com/` |
| Passport Auth | `https://passport.baidu.com/` |
| Passport Web Proxy & SDK Config (`logonbd.dll`) | `https://wappass.baidu.com/` |
| Push Channel SDK (`channelpcsdk.dll`) | `https://channel.api.duapp.com/` |
| P2P Signaling & POP (`kernel.dll`) | `https://alltbcsp2p.baidu.com/`, `http://nj.t.bcsp2p.baidu.com/` |
| Auto-Update & Statistics (`kernel.dll`, `KernelUpdate.exe`) | `http://update.pan.baidu.com/` |
| Sentry Minidump (`browserengine.dll`) | `https://netdiskstry.baidu.com/` |
| Speech SDK (`SpeechSDK.dll`) | `https://upl.baidu.com/`, `https://vse.baidu.com/`, `https://mse.baidu.com/`, `https://vop.baidu.com/`, `http://180.76.76.200/` |
| Telemetry Beacon (`logonbd.dll`) | `https://nsclick.baidu.com/` |
| HTTP DNS fallback (`bnusdk.dll @ 0x180d065a0`) | `180.76.76.112` (IPv4), `240c:4006::6666` (IPv6) |

### 1.2 App IDs

| Scope | Parameter & Value | Ref |
|---|---|---|
| Personal Netdisk | `app_id=250528` | `browserengine.dll @ 0x181842d24`, `kernel.dll @ 0x180764450` |
| Enterprise (`mid_enterprise_v2`) | `app_id=24029990` | `browserengine.dll @ 0x181842d30` |
| OSTP Shared Space | `app_id=118511220` | `bnusdk.dll @ 0x18028bd30`, `core.asar @ 2290614` |
| Push / DSS Channel | `appid=1981342` | `YunLogic.dll @ 0x180613749` |

---

## 2. Parameter & Token Provenance

How every client parameter, header token, and session variable is obtained or generated:

| Value | How It Is Obtained / Generated | Ref |
|---|---|---|
| `app_ver` | Client version string, e.g. `"8.11.2.101"` (latest manifest: `GET https://pan.baidu.com/disk/cmsdata?do=client`) | `core.asar @ 78886000` |
| `sdk_ver` | Hardcoded Upload SDK version `"1.2.1.212"` | `bnusdk.dll @ 0x18029d5e0` |
| `kernel_ver` | Hardcoded P2SP kernel version `"3.0.20.234"` | `kernel.dll @ 0x1807e3a80` |
| `clienttype` | Platform enum: `"8"` (Windows), `"21"` (macOS), `"35"` (Linux / UOS / LoongArch / OHOS) | `core.asar @ 78886250` |
| `win64` | `"1"` on 64-bit Windows | `browserengine.dll @ 0x1805f5550` |
| `platform` | `"Windows"` (`win32`), `"Mac"` (`darwin`), `"Linux"` (`linux` x64), `"Linux-aarch64"`, `"Linux-loong64"`, `"Linux-mips64el"` | `core.asar @ 78885400` |
| `os_ver` | OS release truncated before first `'-'` (e.g. `10.0.22631`). In `bnusdk.dll`, `GetVersionExW` formatted as `%d.%d.%d` | `core.asar @ 78886350`, `bnusdk.dll @ 0x1802a79d0` |
| `channel_id` | Default `"00000000000000000000000040000001"` (Windows), `"1099a"` / `"1099b"` (macOS / MAS), `"00000000"` (Linux), `"00000010"` (UOS), `"00000011"` (LoongArch), `"00000012"` (OHOS) | `core.asar @ 78886060` |
| `channel` | `f"{platform}_{os_ver}_Uniyunguanjia_netdisk_{channel_id}"` | `core.asar @ 78886644` |
| `devuid` | Persisted hardware+GUID token with embedded CRC-32: `BDIMXV2-O_<24_hex><crc32_8_hex>-C_<cpu>-D_<disk>-M_<mac>-V_<vol>` (§3.1) | `AppUtil.dll @ 0x180039220`, `browserengine.dll @ 0x180292130` |
| `cuid` | Always `""` (empty string) on desktop | `browserengine.dll @ 0x1805c5c30` |
| `BDUSS` | Passport session cookie from `GET /v2/api/bdusslogin` (§5.1) | `logonbd.dll @ 0x1803792e0` |
| `ptoken` | Passport token from `GET /v2/api/bdusslogin` (§5.1) | `logonbd.dll @ 0x1803792e0` |
| `PASS_STOKEN` | Passport-scoped `stoken` from `GET /v2/api/bdusslogin` (§5.1) | `logonbd.dll @ 0x1803792e0` |
| `STOKEN` | Product-scoped (`netdisk`) `stoken` from `POST /v3/login/api/auth` (§5.2) | `YunLogic.dll @ 0x1800c8830`, `logonbd.dll @ 0x180397b70` |
| `uk` | 64-bit Netdisk user key from `POST /api/account/uinfo?udr=1` (or `login_info.uk` in `/api/loginStatus`) | `core.asar @ 827167` |
| `uid` | 64-bit Passport user ID (`uk_to_uid(uk)` exact bijection; §3.2) used for RC4 `uinfo` decryption and `rand`/`rand2`/`kernel_rand` | `kernel.dll @ 0x1800c4060`, `0x180450380` |
| `bdstoken` | CSRF/action token from `POST /api/loginStatus` (`login_info.bdstoken`) or `GET /api/gettemplatevariable?fields=["bdstoken"]` | `core.asar @ 26343919`, `app.asar @ 91117013` |
| `uinfo` | Base64+RC4-encrypted session signing key returned by `POST /api/report/user` (§5.3) | `core.asar @ 26343919` |
| `sign_key` | Plaintext session signing key decrypted from `uinfo` with RC4 key `str(uid)` (NOT `str(uk)`; §3.2) | `browserengine.dll @ 0x1805bd940` |
| `vip` / `vip_flag` | `0` (normal), `1` (VIP), `2` (SVIP); computed from `GET /rest/2.0/membership/user?method=query` (§5.3) | `core.asar @ 2217878`, `78755100` |
| `vip_level` | Integer VIP level from `level_info` in membership/user info (default `0`) | `core.asar @ 13317051`, `13657374` |
| `time` | Current Unix timestamp in whole seconds (base-10 ASCII) | `browserengine.dll @ 0x1805c39a0` |
| `rand` / `rand2` | Per-request SHA-1 signatures derived from `BDUSS`, `uk`, `sign_key`, `time`, `devuid` (§3.3) | `browserengine.dll @ 0x1805c39a0`, `bnusdk.dll @ 0x18028ac20` |
| `logid` / `dp-logid` | Per-request trace ID `percent_encode(base64(f"{time},{rand_u32}"))` (§3.3) | `browserengine.dll @ 0x1805dffe0` |
| `kernel_rand` | Per-request SHA-1 signature for `d.pcs.baidu.com` (§3.4) | `kernel.dll @ 0x1800c7b50` |
| `open_pflag` | `0` (default) or `1` (P2P/proxy flag from local client config) | `browserengine.dll @ 0x1805ceb30`, `kernel.dll @ 0x1800c9510` |
| `ehps` | HTTPS flag for PCS locate responses: default `0` (`network.ehps_value`) | `kernel.dll @ 0x180818680`, `bnusdk.dll @ 0x18028ce30` |
| `eck` | Request transit-encrypted CDN URLs: `1` (enabled, requires §8.3 decryption) or `0` (plaintext CDN) | `kernel.dll @ 0x1807664b0` |
| `ndut_fmt` | Optional device-attestation cookie from `sec_sdk.dll`; omitted when empty | `kernel.dll @ 0x1807e3a80` |
| `uploadid` | Per-file upload session ID returned by `POST /api/precreate` (§7.3) | `bnusdk.dll @ 0x180221570` |
| `randsk` / `sekey` | Share access token returned by `POST /share/verify` (§9) | `core.asar @ 30849828` |
| `cid` | Enterprise organization ID (`"0"` for personal); returned by `/api/enterprise/organization/*` | `browserengine.dll @ 0x1805cfc20` |
| `tkappid` | Ticket system app ID, hardcoded `10000` | `browserengine.dll @ 0x180966b50`, `0x181844790` |
| `priviledge_id` | Acceleration ticket ID from `priviledge_list[]` in `POST /rest/2.0/membership/priviledge?method=query&type=16` (§13) | `browserengine.dll @ 0x18092b4f0` |
| `device_id` / `device_token` | DSS push device credentials returned by `POST /rest/2.0/dss/device?method=register` | `browserengine.dll @ 0x180659780` |
| `thirdticket_ak` / `thirdticket_secret_key` | Config keys under `"application"` used to sign `/rest/2.0/mirror/ticket/thirdcreate` (§3.7) | `browserengine.dll @ 0x180f21010` |

---

## 3. Identifiers, Headers & Signing Calculations

Unless stated otherwise:
- String concatenations use raw ASCII/UTF-8 bytes with **no separator** between fields.
- `hex_lower(bytes)` is lowercase hex (`0-9a-f`); `hex_upper(bytes)` is uppercase hex (`0-9A-F`).
- `time` is whole Unix seconds (base-10 ASCII); `uk` is 64-bit integer user ID (base-10 ASCII).

### 3.1 `devuid` Generation (`BDIMXV2-O_...`)

Ref: `AppUtil.dll @ 0x180039220`, `0x18003bfe0`, `0x180053080`; `browserengine.dll @ 0x180292130`, `0x180f7bbe0`, `0x180f7a6d0`, `0x180f7abd0`, `0x180f7afa0`; `bnusdk.dll @ 0x18010b5f0`.

1. **Generate & persist `pc_code` (once per installation):**
   - Generate 16 cryptographically random bytes (GUID / `CryptGenRandom`) and format as 32 **uppercase** hex chars (`[0-9A-F]{32}`, no hyphens). Persist locally as `local_info.pc_code`.
2. **Build hardware fingerprint `pc_guid` (`CreatePCGuid::get_pc_guid` @ `0x180f7bbe0`):**
   ```text
   pc_guid = f"C_{cpu}-D_{disk}-M_{mac}-V_{vol}"
   ```
   - `cpu` (`0x180f7abd0`): If CPUID processor serial bit (`0x40000`) is set, `"%08X%08X%08X"` (24 uppercase hex); otherwise `"0"` (on modern CPUs this is `"0"`).
   - `disk` (`0x180f7afa0`): System drive hardware disk serial (uppercase alphanumeric, spaces stripped); fallback `"0"`.
   - `mac` (`0x180f7a6d0`): First non-virtual physical network adapter MAC address from `GetAdaptersAddresses`, formatted as 12 uppercase hex chars (`"%02X%02X%02X%02X%02X%02X"`, no colons/hyphens); fallback `"0"`.
   - `vol` (`0x180f7afa0`): System volume serial number (`GetVolumeInformation` on `C:\` or first fixed drive), formatted as 8 uppercase hex chars (`"%08X"`); fallback `"0"`.
3. **Compute embedded IEEE 802.3 CRC-32 checksum:**
   - Take the first 24 chars of `pc_code` and append `"00000000"`:
     ```text
     placeholder = f"BDIMXV2-O_{pc_code[0:24]}00000000-{pc_guid}"
     crc32_val   = CRC32_IEEE(ascii(placeholder))   // poly 0xEDB88320, init 0xFFFFFFFF, xorout 0xFFFFFFFF
     ```
   - Replace the trailing `"00000000"` with `crc32_val` formatted as 8 **uppercase** hex chars (`"%08X"`):
     ```text
     devuid = f"BDIMXV2-O_{pc_code[0:24]}{crc32_val:08X}-{pc_guid}"
     ```
   - Note: `len("BDIMXV2-O_") + 32 + len("-") == 43`, so `devuid[43:]` always begins with `"C_"` (`browserengine.dll @ 0x180292890`).

**Test Vector:**
- `pc_code     = "A1B2C3D4E5F6478990123456789ABCDE"`
- `pc_guid     = "C_0-D_0-M_001122334455-V_1A2B3C4D"`
- `placeholder = "BDIMXV2-O_A1B2C3D4E5F647899012345600000000-C_0-D_0-M_001122334455-V_1A2B3C4D"`
- `crc32_val   = 0x7AE1AFD8`
- `devuid      = "BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D"`

### 3.2 `uid` ↔ `uk` Bijection & Session `sign_key` Decryption (`uinfo` -> `sign_key`)

Ref: `kernel.dll @ 0x1800c4060`, `0x180450380`; `browserengine.dll @ 0x1805bd940`, `0x18027e5f0` (Base64), `0x1811275b0` (`RC4_set_key`), `0x181127760` (`RC4`).

All four native DLLs (`YunLogic.dll`, `browserengine.dll`, `bnusdk.dll`, `kernel.dll`) maintain two distinct 64-bit IDs (`uid` = Passport UID, `uk` = Netdisk user key) and use **`uid`** (NOT `uk`) for RC4 `uinfo` decryption and SHA-1 `rand`/`rand2`/`kernel_rand` signing.

```text
u   = uid.to_le_bytes()
uk  = u64::from_le_bytes([u[2]^0xDF, u[0]^0x4E, u[3]^0x04, u[1], u[6], u[4], u[5], u[7]&0x7F])

k   = uk.to_le_bytes()
uid = u64::from_le_bytes([k[1]^0x4E, k[3], k[0]^0xDF, k[2]^0x04, k[5], k[6], k[4], k[7]&0x7F])
```

1. Read `uinfo` string from `POST https://pan.baidu.com/api/report/user` (§5.3).
2. Standard RFC 4648 Base64 decode (`+`, `/`, `=` padding) -> `ciphertext`.
3. `rc4_key = ascii(str(uid))` (from `bdusslogin.res.uid` or `uk_to_uid(uk)`).
4. Standard RC4 (no drop-N):
   - **KSA:** `S[0..255] = 0..255`, `j = 0`. For `i = 0..255`: `j = (j + S[i] + rc4_key[i % len(rc4_key)]) & 0xFF`; swap `S[i], S[j]`.
   - **PRGA:** `i = j = 0`. For each byte `c` of `ciphertext`: `i = (i + 1) & 0xFF`; `j = (j + S[i]) & 0xFF`; swap `S[i], S[j]`; emit `c ^ S[(S[i] + S[j]) & 0xFF]`.
5. Interpret output bytes as ASCII `sign_key`.

**Test Vector:**
- `uid = "1234567890"` (`uk = "38640713"`), `uinfo = "r1SUbCg2dx637GoaYd61fmMXwVgR8aXO"` -> `sign_key = "example_session_sign_key"`

### 3.3 Desktop & `bnusdk` Common Query Suffix (`rand`, `rand2`, `logid`)

Ref: `browserengine.dll @ 0x1805f5550`, `0x1805c39a0`, `0x180298bb0`, `0x1805dffe0`; `bnusdk.dll @ 0x18028fe30`, `0x18028ac20`.

Appended to `pan.baidu.com` desktop requests (`PanDesktopRand2`):
```text
clienttype=8&channel=<channel>&version=<app_ver>&devuid=<devuid>&win64=1&rand=<rand>&time=<time>&rand2=<rand2>&vip=<vip_flag>&vip_level=<vip_level>&logid=<logid>
```
Appended to `bnusdk` `pan.baidu.com` and `d.pcs.baidu.com` requests (`BnusdkRand2`, including `locateupload` and `superfile2`):
```text
[app_id=250528&]clienttype=8&version=<app_ver>&devuid=<devuid>&channel=<channel>&rand=<rand>&time=<time>&rand2=<rand2>&vip=<vip_flag>&logid=<logid>
```
- `User-Agent` uses `WindowsBaiduYunGuanJia` on Windows and `UniBaiduYunGuanJia` on macOS/Linux (`core.asar @ 78886361`).
- `superfile2` sends `POST multipart/form-data` (`name="filename"; filename="name"`, `Content-Type: application/octet-stream`), NOT raw bytes (`bnusdk.dll @ 0x180201290 -> 0x1800852e0`).
- `/api/batch/partcommit` sends `uploadid`, `path`, and `x-enable-resume=1` in the query string (`bnusdk.dll @ 0x180220400, 0x1802284d0`).
- `/share/pset` creates shares; mutating share/recycle endpoints attach `bdstoken`; `cloud_dl` requests attach `app_id=250528`.

Formulas (using Passport `uid = uk_to_uid(uk)`):
```text
bduss_sha1 = hex_lower(SHA1(ascii(BDUSS)))
rand       = hex_lower(SHA1(ascii(bduss_sha1 + str(uid) + sign_key + str(time) + devuid)))
rand2      = hex_lower(SHA1(ascii(
                 bduss_sha1 + str(uid) + sign_key + str(time) + devuid
                 + str(clienttype) + "Nd2lU17rnks8U0A3YK5xScrE8PC7Vwhv" + app_ver
             )))
logid      = percent_encode(base64_std(ascii(f"{time},{rand_u32}")))
```

**Test Vector** (`BDUSS="EXAMPLE_BDUSS_VALUE"`, `uid="1234567890"`, `sign_key="example_session_sign_key"`, `time="1700000000"`, `devuid="BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D"`, `clienttype="8"`, `app_ver="8.11.2.101"`, `rand_u32=123456`):
- `bduss_sha1 = "2c8117d3d9f8fe559d00cf7c5654f91c0e71f3f9"`
- `rand       = "fe41e1f626ddd73b6b1a354f4ea5ecbafa8b6c99"`
- `rand2      = "e31df5cc884c567c96cf01334821a2d871e20703"`
- `logid      = "MTcwMDAwMDAwMCwxMjM0NTY%3D"`

### 3.4 PCS Kernel Query Suffix (`kernel_rand` & `psign`)

Ref: `kernel.dll @ 0x1807e3a80`, `0x1800c7b50`, `0x1800be910`, `0x1807e58e0`, `0x180755130`, `0x1807554e0`.

`locatedownload` sends `POST` with a 1-byte `" "` `application/x-www-form-urlencoded` body, `Cookie: BDUSS=<bduss>;STOKEN=<stoken>`, sorted percent-encoded query keys, optional `rand=<kernel_rand>` (when `sign_key` is non-empty), and trailing `psign=<psign>`:
```text
&channel=0&clienttype=8&devuid=<devuid>[&ndut_fmt=<sec_cookie>][&rand=<kernel_rand>]&time=<time>&version=3.0.20.234&version_app=8.11.2.101&psign=<psign>
```

Formulas:
```text
KERNEL_DEFAULT_PSIGN_SK = "P7Fs7XWt0G1G0ZqmSVAXfYqt4K87xWnz"   // kernel.dll @ 0x1800be910
kernel_rand = hex_lower(SHA1(ascii(bduss_sha1 + str(uid) + sign_key + str(time) + devuid)))
param_md5   = hex_lower(MD5("".join(enc_v for (k, enc_v) in sorted_by_key(encoded_pairs) if k != "psign")))
psign       = hex_lower(MD5(param_md5 + KERNEL_DEFAULT_PSIGN_SK))
```
- Transit encryption `slice_size` is carried inside `encrypt_key.slice_size` (`kernel.dll @ 0x1807554e0`).
- Transit `CFB` mode uses OpenSSL **AES CFB-1** (`CRYPTO_cfb128_1_encrypt`, `kernel.dll @ 0x1800ea0e0`), not CFB-128.
- Secondary `c_pcs_host` `pcs_sk`: `"4b46bd51702ba7473f2bcf906519e013"` (`kernel.dll @ 0x180818680`).

### 3.5 Passport `/v3/login/api/auth` Signature (`sig`)

Ref: `YunLogic.dll @ 0x1800c8830`, `0x1800cfea0`; `logonbd.dll @ 0x180397b70`.

```text
PASSPORT_SIGN_KEY = "0c2d71b9d3aee3947c59a7480df05e85"
sig = hex_lower(MD5(ascii(
    f"appid=1&bduss={bduss}&ptoken={ptoken}&return_type=1&tpl=netdisk&tpl_list={tpl_list}&sign_key={PASSPORT_SIGN_KEY}"
)))
```
- Sorted alphabetically by key; raw (un-URL-encoded) values concatenated before `&sign_key=...`.
- **Test Vector** (`bduss="EXAMPLE_BDUSS_VALUE"`, `ptoken="EXAMPLE_PTOKEN"`, `tpl_list="netdisk"`):
  - `sig = "f848ecf7add9c4ff58342d9b51e3d0fc"`

### 3.6 Document Preview `rand`

Ref: `core.asar @ 1093754`, `3072465`.

```text
preview_rand = hex_lower(MD5(ascii(BDUSS + "vfDeNX3gzCIcghw3HkZL0e6xlvtRXF71" + str(time))))
```
- **Test Vector** (`BDUSS="EXAMPLE_BDUSS_VALUE"`, `time="1700000000"`):
  - `preview_rand = "64688eac51cf03cd4420d4aa5194f60d"`

### 3.7 Third-Party Video Ticket Signature (`mirror/ticket/thirdcreate` `sign`)

Ref: `browserengine.dll @ 0x180f21010`, `0x180f21760`, `0x18112f790` (`SHA1`), `0x18027f950` (`hex_lower`).

```text
timestamp = str(unix_seconds)
sign      = hex_lower(SHA1(ascii(thirdticket_secret_key + timestamp + thirdticket_ak)))
```
- `thirdticket_secret_key` and `thirdticket_ak` are read from the client's `"application"` configuration store (`thirdticket_secret_key` first, then `timestamp`, then `thirdticket_ak`).
- **Test Vector** (`thirdticket_ak="EXAMPLE_AK"`, `timestamp="1700000000"`, `thirdticket_secret_key="EXAMPLE_SECRET"`):
  - `sign = "1d90d02671ba8c9758db09ff579a9bd45f4632cd"`

### 3.8 XPAN FX Product Signature (`POST /rest/2.0/xpan/fx/product`)

Ref: `browserengine.dll @ 0x180e456d0`.

```text
XPAN_FX_SIGN_SALT = "wwtBgEbUKS"
sign = hex_lower(MD5(ascii("10" + str(timestamp) + XPAN_FX_SIGN_SALT)))
```
- **Test Vector** (`timestamp="1700000000"`):
  - `sign = "d5772a4c9081d84c823284ad2e3630f3"`

### 3.9 VideoWall Start Signature (`POST /videowall/manage/start`)

Ref: `browserengine.dll @ 0x180ecf600`.

```text
VIDEOWALL_SIGN_SALT = "3df5ie"
sign = hex_lower(MD5(ascii(str(timestamp) + VIDEOWALL_SIGN_SALT)))
```
- **Test Vector** (`timestamp="1700000000"`):
  - `sign = "1435e922b79399b3d2709381d01e049c"`

### 3.10 DSS Collaborative Push Signature (`POST /rest/2.0/dss/collaborativepush?method=report`)

Ref: `browserengine.dll @ 0x18065be70`.

```text
DSS_COLLAB_SIGN_SALT = "_netdisk_dss"
sign = hex_lower(MD5(ascii(device_id + "_" + str(st) + DSS_COLLAB_SIGN_SALT)))
```
- **Test Vector** (`device_id="dev_987654"`, `st="1700000000"`):
  - `sign = "ec96650b3aadd6d65550fe685e5629af"`

### 3.11 Passport SAPI Form Signature (`logonbd.dll` `/v2/sapi/*`, `/v3/ucenter/checkusername`)

Ref: `logonbd.dll @ 0x18036f0f0, 0x18037bb40`.

```text
filtered = [(k, v) for (k, v) in sorted_by_key(params) if k != "sign_key"]
preimage = join(f"{k}={v}&" for (k, v) in filtered) + f"sign_key={sign_key}"
sig = hex_lower(MD5(utf8(preimage)))
```
- **Test Vector** (`tpl="netdisk"`, `appid="1"`, `sign_key="EXAMPLE_SAPI_KEY"`):
  - `sig = "4653e0a3d340d4dfd45c3442fcf8d4d1"`

### 3.12 PCS Adv Request Token (`GET /rest/2.0/pcs/adv`)

Ref: `core.asar:2484.js @ 19107`.

```text
s = f"{timestamp_ms}:{hex_lower(MD5(utf8(sk + str(timestamp_ms) + pid)))}"
```
- **Test Vector** (`sk="EXAMPLE_SK"`, `timestamp_ms=1700000000000`, `pid="10045"`):
  - `s = "1700000000000:0429841ae9b929df17c6ab8124c7e837"`

### 3.13 Activity Entry `rand` (`GET /act/api/activityentry`, non-Windows)

Ref: `core.asar:renderer.js @ 7891578`.

```text
rand = hex_lower(MD5(utf8(bduss + "vfDeNX3gzCIcghw3HkZL0e6xlvtRXF71" + str(unix_secs))))
```
- **Test Vector** (`bduss="EXAMPLE_BDUSS_VALUE"`, `unix_secs=1700000000`):
  - `rand = "64688eac51cf03cd4420d4aa5194f60d"`

### 3.14 Task Score Save `token` (`POST /api/taskscore/tasksave`)

Ref: `core.asar:2842.js @ 2161451`.

```text
TASKSCORE_SIGN_SALT = "ae82c240578eb391de93c2f4c3dfc3ba"
token = hex_lower(MD5(utf8(f"{task_id}_{uk}_{desktop_rand}_{unix_secs}_{TASKSCORE_SIGN_SALT}")))
```
- **Test Vector** (`task_id="task_1"`, `uk=1234567890`, `desktop_rand="RAND_HEX"`, `unix_secs=1700000000`):
  - `token = "64a093fa249a7b3ae43634229cc44e50"`

---

## 4. HTTP Headers & `User-Agent`

### 4.1 `User-Agent` by Subsystem

| Subsystem | `User-Agent` | Ref |
|---|---|---|
| Netdisk API (`pan.baidu.com`) | `netdisk;8.11.2.101;PC;PC-Windows;<os_ver>;WindowsBaiduYunGuanJia` | `browserengine.dll @ 0x1805f7eb0`, `core.asar @ 78886644` |
| Upload SDK (`bnusdk`) | `bnusdk;1.2.1.212;PC;PC-Windows;<major>.<minor>.<build>;bnusdk` | `bnusdk.dll @ 0x1802a79d0`, `0x18029d5e0` |
| PCS Download & `locatedownload` | `netdisk;P2SP;3.0.20.234;netdisk;8.11.2.101;PC;PC-Windows;<os_ver>;WindowsBaiduYunGuanJia` | `kernel.dll @ 0x180d304c0` |
| Kernel `superfile2` | `netdisk;p2sp;` | `kernel.dll @ 0x18043d880` |
| Passport Auth (`passport.baidu.com`) | `ie; windowsSdk` | `logonbd.dll @ 0x180492dc0` |

### 4.2 Common Request Headers

```http
Accept: */*
Accept-Language: zh-CN
Accept-Encoding: gzip, deflate
Content-Type: application/x-www-form-urlencoded
Cookie: BDUSS=<bduss>;STOKEN=<stoken>
```

---

## 5. Authentication & Session Bootstrap

### 5.1 Passport QR Code Login

#### `GET https://passport.baidu.com/v2/api/getqrcode` (`logonbd.dll @ 0x180377e60`)
Query: `lp=pc&tpl=netdisk&client=windows&clientfrom=winsdk&callback=`

Response:
```json
{ "errno": 0, "imgurl": "...", "sign": "<channel_id>" }
```

#### `GET https://passport.baidu.com/channel/unicast` (`logonbd.dll @ 0x1803788f0`)
Query: `channel_id=<sign>&tpl=netdisk&apiver=v3&client=windows&clientfrom=winsdk&callback=`

Long-poll until confirmed; returns `channel_v` containing the login `v` (`bduss` ticket).

#### `GET https://passport.baidu.com/v2/api/bdusslogin` (`logonbd.dll @ 0x1803792e0`)
Query: `bduss=<bduss>&callback=&tpl=netdisk&clientfrom=winsdk&client=windows&apiver=v3&display=pcsdk`

Treats both `errno == 0` and `errno == 110000` as success (`logonbd.dll @ 0x180345430`). Credentials are returned inside the nested `res` JSON object (`bduss`, `ptoken`, `stoken_list.netdisk`, `stoken`, `uid`, `uname`/`displayname`). When `res.stoken_list["netdisk"]` is present, `logonbd.dll @ 0x180367af0` and `YunLogic.dll @ 0x180077bc0` use it directly as the product-scoped `netdisk` `STOKEN` without calling `/v3/login/api/auth/`.

### 5.2 Product `STOKEN` Exchange

#### `POST https://passport.baidu.com/v3/login/api/auth/` (`browserengine.dll @ 0x180296160`)
Form body (`sig` computed per §3.5):
```text
appid=1&bduss=<bduss>&ptoken=<ptoken>&return_type=1&tpl=netdisk&tpl_list=netdisk&sig=<sig>
```
Returns product-scoped `stoken` for `netdisk` (used in `Cookie: BDUSS=<bduss>;STOKEN=<stoken>`).
Note: `logonbd.dll @ 0x180398bc0` / `0x18039b2c0` also calls `/v3/login/api/auth/` during initial SDK login using a separate raw-concatenation form field `sign = hex_lower(MD5(appid + tpl + bduss + sign_key))`.

### 5.3 Post-Login Session Bootstrap

`PanBootstrap` endpoints (`/api/account/uinfo`, `/api/loginStatus`, `/api/report/user`) append the unsigned desktop common query suffix (`clienttype`, `channel`, `version`, `devuid`, `win64`, `vip`, `vip_level`, `logid`) matching `browserengine.dll @ 0x1805c39a0` when `sign_key` is not yet known; omitting `clienttype` on `/api/loginStatus` causes `errno=2` (`参数错误`).

| Order | Method & Path | Params / Body | Response Fields & Parsing | Ref |
|---|---|---|---|---|
| 1 | `POST /api/account/uinfo?udr=1` | `{}` | `uk`, `mdr`, `wdr`, `username` | `core.asar @ 827167` |
| 2 | `POST /api/loginStatus` | `{}` | `login_info.{bdstoken, uk, username}` | `core.asar @ 26343919` |
| 3 | `POST /api/report/user` | `action=pc_uniyunguanjia_login&need_boardinfo=1` | `uinfo` -> decrypt to `sign_key` (§3.2) | `core.asar @ 26343919`, `94690815` |
| 4 | `GET /api/pantoken` | §3.3 common params | Session token refresh | `browserengine.dll @ 0x1805bff20` |
| 5 | `GET /rest/2.0/membership/user?method=query` | §3.3 common params | Compute `vip_flag` & `vip_level` (see below) | `core.asar @ 2217878`, `78729857` |
| 6 | `GET /api/quota` | §3.3 common params | `total`, `used`, `free`, `expire` | `browserengine.dll @ 0x1805dfad0` |

**`vip_flag` calculation from `/rest/2.0/membership/user?method=query` (`core.asar @ 2217878`, `78755100`):**
```text
vip_flag = 0                                   // 0 = normal, 1 = vip, 2 = svip
for item in response.product_infos:
    if item.cluster == "vip" and item.product_name != "vip0":
        if item.start_time <= response.currenttime <= item.end_time:
            if item.detail_cluster == "svip":
                vip_flag = 2
            elif vip_flag != 2:
                vip_flag = 1
vip_level = response.level_info.current_level  // default 0
```

Alternative `bdstoken` lookup: `GET /api/gettemplatevariable?fields=["bdstoken"]` (`app.asar @ 91117013`).

---

## 6. File System & Metadata (`https://pan.baidu.com`)

All endpoints in §6 append the §3.3 common query suffix.

### 6.1 Listing, Delta Sync & Search

| Method & Endpoint | Query / Form Parameters | Notes / Response | Ref |
|---|---|---|---|
| `GET /api/list` | `dir=<enc_path>&page=<int>&num=<int>[&order=name\|time\|size][&desc=0\|1][&folder=1&web=1]` | Returns `list[]` (`fs_id`, `path`, `server_filename`, `size`, `isdir`, `md5`, `server_mtime`, `server_ctime`, `local_mtime`, `local_ctime`, `category`) | `browserengine.dll @ 0x1805cfc20`, `0x1805d2330` |
| `GET /api/filediff` | `block_list=0&cursor=<cursor\|null>&count=<int>[&agver=<int>&md5=<md5>&path=<enc>][&deviceid=<devuid>]` | Incremental sync: returns `entries[]`, `cursor`, `has_more`, `reset` | `browserengine.dll @ 0x1805ce650`, `0x1804aeee0` |
| `GET /api/filediffcheck` | `appid=250528` | Diff integrity verification | `browserengine.dll @ 0x1805dc720` |
| `GET /api/search` | `recursion=1&key=<enc_kw>&page=<uint>&num=<uint>[&dir=<enc_path>]` | Recursive filename search | `browserengine.dll @ 0x1805d1500` |
| `GET /api/categorylist` | `category=<1..7>&page=<uint>&num=<uint>` | `1`=video, `2`=audio, `3`=image, `4`=doc, `5`=app, `6`=other, `7`=torrent | `browserengine.dll @ 0x1805cf280` |
| `POST /api/filemetas` | Form: `target=["/a","/b"]` (or `fsids=[...]&dlink=1&thumb=1&extra=1`) | Batch metadata lookup (`info[]`) | `browserengine.dll @ 0x1805d0340`, `0x180497c70` |
| `GET /api/dirsize` | `path=<enc_path>` | Recursive directory size | `core.asar @ 78732800` |
| `GET /recent/listv2` | §3.3 common params | Recently accessed files | `core.asar @ 78734400` |

### 6.2 Mutations (`create`, `filemanager`, `taskquery`)

| Operation | Method & Path | Form Body (`application/x-www-form-urlencoded`) | Ref |
|---|---|---|---|
| Create directory | `POST /api/create` | `path=<enc>&isdir=1&size=0&block_list=[]&method=post&rtype=0` | `bnusdk.dll @ 0x18021df70` |
| Delete | `POST /api/filemanager?opera=delete[&async=1\|2]` | `filelist=["/a","/b"]` or `filelist=[{"path":"/a","base_revision":<i64>}]` | `browserengine.dll @ 0x1805cdf60`, `0x1804b7aa0` |
| Rename | `POST /api/filemanager?opera=rename[&async=2]` | `filelist=[{"path":"/old","newname":"new.txt"[,"ondup":"fail\|newcopy\|overwrite"][,"base_revision":<i64>]}]` | `browserengine.dll @ 0x1805d0df0`, `0x1804bf260` |
| Move | `POST /api/filemanager?opera=move[&async=2]` | `filelist=[{"path":"/src/a","dest":"/dst","newname":"a"[,"ondup":"..."][,"base_revision":<i64>]}]` | `browserengine.dll @ 0x1805d06e0`, `0x1804bcbb0` |
| Copy | `POST /api/filemanager?opera=copy[&async=2]` | `filelist=[{"path":"/src/a","dest":"/dst","newname":"a"[,"ondup":"..."][,"base_revision":<i64>]}]` | `browserengine.dll @ 0x1805cd410`, `0x1804bcbb0` |
| Poll async task | `GET /api/taskquery?taskid=<id>` | Returns `status`: `success` / `running` / `failed` | `core.asar @ 827167` |

### 6.3 Revisions, Archives & Media

| Operation | Method & URL | Parameters | Ref |
|---|---|---|---|
| List revisions | `GET /api/revision/list` | `path`, `fs_id` | `core.asar @ 78734947` |
| Revert revision | `POST /api/revision/revert` | `path`, `revision` | `core.asar @ 78734994` |
| List archive entries | `GET /api/zipfile/list` | `path`, `subpath`, `start`, `limit` | `core.asar @ 78730989` |
| Extract archive entry | `POST /api/zipfile/copy` | `path`, `subpath`, `to_path` | `core.asar @ 78731034` |
| Media info | `GET /api/mediainfo` | `app_id=250528&type=<profile>&path=<enc>&ehps=0` | `browserengine.dll @ 0x1805d4fe0` |
| HLS stream | `GET /api/streaming` | `app_id=250528&type=<M3U8_AUTO_1080\|M3U8_MP4_265_480\|M3U8_THUMB_JPEG_160>&path=<enc>&ehps=0[&isplayer=1&check_blue=1]` | `browserengine.dll @ 0x1805ecb50`, `0x1805d9bb0` |
| Subtitles | `GET /api/resource/subtitle` | `path`, `type=M3U8_SUBTITLE_SRT` | `core.asar @ 78730947`, `browserengine.dll @ 0x180a4ac90` |
| Thumbnail | `GET https://pcsdata.baidu.com/rest/2.0/pcs/thumbnail` | `method=generate&path=<enc>&quality=<q>&width=<w>&height=<h>` | `core.asar @ 78730908` |

---

## 7. File Upload (`bnusdk`)

Upload requests use the `bnusdk` `User-Agent` (§4.1) and §3.3 desktop signing parameters.

### 7.1 Upload Calculations (Chunk Sizing, Hashes, Offsets, CRC-32)

1. **`block_size` (`bnusdk.dll @ 0x18021ded0`):**
   ```text
   block_size = 4_194_304                    // 0x400000 = 4 MiB
   if file_size > 4_294_967_296:             // 0x1_0000_0000 = 4 GiB
       while (block_size << 10) < file_size: // keep part count <= 1024
           block_size *= 2
   ```
   | File Size Range | `block_size` | Max Parts |
   |---|---|---|
   | `0 B` – `4 GiB` | `4 MiB` (`4,194,304`) | `1024` |
   | `(4 GiB, 8 GiB]` | `8 MiB` (`8,388,608`) | `1024` |
   | `(8 GiB, 16 GiB]` | `16 MiB` (`16,777,216`) | `1024` |
   | `(16 GiB, 32 GiB]` | `32 MiB` (`33,554,432`) | `1024` |
   | `(32 GiB, 64 GiB]` | `64 MiB` (`67,108,864`) | `1024` |

2. **Part count & byte ranges:**
   - `part_count = max(1, ceil(file_size / block_size))` (a 0-byte file has 1 empty part with MD5 `d41d8cd98f00b204e9800998ecf8427e`).
   - For `partseq` in `0 .. part_count - 1`:
     ```text
     partoffset = partseq * block_size
     part_end   = min(partoffset + block_size, file_size)
     part_bytes = file[partoffset .. part_end]
     part_size  = part_end - partoffset
     ```
3. **Digests & checksums:**
   - `content-md5`: `hex_lower(MD5(file[0 .. file_size]))` (32-char lowercase hex).
   - `slice-md5` (`bnusdk.dll @ 0x1802024c0`): `hex_lower(MD5(file[0 .. 262144]))` (first `256 KiB` = `0x40000` bytes). Omit `&slice-md5=` if `file_size < 262144`.
   - `block_list`: JSON array of per-part MD5 strings `["<hex_lower(MD5(part_0))>","<hex_lower(MD5(part_1))>",...]`. For `api/create?a=commit`, pass the `md5` strings returned by each `superfile2` part upload response.
   - `part_crc32` (for `api/batch/partcommit`): unsigned 32-bit decimal IEEE 802.3 CRC-32 (`0xEDB88320`) of `part_bytes`.
4. **Concurrency defaults (`bnusdk.dll @ 0x180d065a0`):**
   - `simultaneous_upload_task_num = 10`
   - `upload_datablock_channel_count_max = 30`
   - `upload_datablock_channel_count_per_big_file = 10` (`file_size > 4 GiB`)
   - `batch_upload_max_block_size = 6 MiB` (`6,291,456`)
5. **Conflict policy `rtype`:** `0` = fail on conflict, `1` = auto-rename on conflict, `2` = rename only if block list differs, `3` = overwrite.

### 7.2 Step 1 — Rapid Upload

#### `POST https://pan.baidu.com/api/rapidupload?<common>` (`bnusdk.dll @ 0x180223ce0`, `0x18028f250`)
Form body:
```text
path=<enc_path>&target_path=<enc_dir>&content-length=<i64>&block_list=["<md5_0>",...]&[uploadid=<enc>&]autoinit=1&[local_mtime=<i64>&][local_ctime=<i64>&]method=post[&rtype=<0..3>]&content-md5=<full_md5>[&slice-md5=<first_256k_md5>]
```
If `errno == 0`, upload completes immediately; otherwise proceed to §7.3.

### 7.3 Step 2 — Precreate

#### `POST https://pan.baidu.com/api/precreate?<common>` (`bnusdk.dll @ 0x180221570`)
Form body:
```text
path=<enc_path>&target_path=<enc_dir>&size=<i64>&isdir=0&block_list=["<md5_0>","<md5_1>",...]&[uploadid=<enc>&]autoinit=1&[local_mtime=<i64>&][local_ctime=<i64>&]method=post[&rtype=<0..3>][&content-md5=<full_md5>][&slice-md5=<first_256k_md5>]
```
Response:
- `return_type == 2`: Instant match on server; file is created (`info`).
- `return_type == 1`: Upload the 0-based `partseq` indices listed in `block_list` using the returned `uploadid`.

### 7.4 Step 3 — Locate Upload Servers

#### `GET https://d.pcs.baidu.com/rest/2.0/pcs/file?method=locateupload&esl=1&ehps=0&upload_version=2.0&<common>` (`bnusdk.dll @ 0x18028ce30`)
Returns `servers[]` (e.g. `https://c3.pcs.baidu.com`, ...) and `client_ip`.

### 7.5 Step 4 — Upload Parts

#### `POST https://<upload_server>/rest/2.0/pcs/superfile2?method=upload&path=<enc_path>&uploadid=<enc_uploadid>&partseq=<idx>&partoffset=<i64>[&x-enable-resume=1][&product_type=enterprise]&<common>` (`bnusdk.dll @ 0x18028f970`)
- Body: `multipart/form-data` carrying raw `part_bytes`.
- Response: `{"md5": "<part_md5>", "partseq": <idx>, "request_id": ...}`.
- Batch small-file variant: `POST .../rest/2.0/pcs/superfile2?method=batchupload&uploadid=<enc>&partseq=<idx>&<common>` (`bnusdk.dll @ 0x18028a6d0`).

### 7.6 Step 4b — Checkpoint & Resume (`> 4 GiB`)

- **Commit part checkpoint (`bnusdk.dll @ 0x18028d430`, `0x18021fd20`):**
  `POST https://pan.baidu.com/api/batch/partcommit?<common>`
  ```text
  part_info={"part_info":[{"part_id":<partseq>,"part_size":<bytes>,"part_md5":"<hex>","part_crc32":<u32>},...]}&uploadid=<enc_uploadid>
  ```
- **Query committed parts (`bnusdk.dll @ 0x18028d9a0`):**
  `POST https://pan.baidu.com/api/batch/getpartlist?<common>` -> returns `part_list[]`.

### 7.7 Step 5 — Finalize

#### `POST https://pan.baidu.com/api/create?a=commit&<common>` (`bnusdk.dll @ 0x18028bd30`, `0x18021df70`)
Form body:
```text
path=<enc_path>&target_path=<enc_dir>&size=<i64>&isdir=0&uploadid=<enc_uploadid>&block_list=["<part_md5_0>","<part_md5_1>",...]&method=post[&rtype=<0..3>][&local_mtime=<i64>][&local_ctime=<i64>]
```

---

## 8. File Download (`kernel`)

Download requests use the PCS `User-Agent` (§4.1) and §3.4 kernel query suffix.

### 8.1 Locate Download URLs (`locatedownload` v4.0)

#### `GET https://d.pcs.baidu.com/rest/2.0/pcs/file` (`kernel.dll @ 0x1807664b0`, `0x1807554e0`)
Query:
```text
path=<enc_path>&app_id=250528&method=locatedownload&check_blue=1&es=1&esl=1&ant=1&ver=4.0&dtype=1&err_ver=1.0&ehps=0&eck=1&vip=<vip>&open_pflag=<0|1>&<kernel_suffix>
```
Optional query params: `&revision=<rev>`, `&local_revision=<rev>`, `&ecp=1`, `&wp_retry_num=<n>`, `&deviceid=<id>`, `&dsize=<bytes>`.

Response JSON:
```json
{
  "urls": [{ "url": "https://...", "rank": 1, "encrypt": 0 }],
  "bakurls": [{ "url": "https://...", "rank": 2, "encrypt": 1 }],
  "client_ip": "1.2.3.4",
  "timestamp": 1700000000,
  "sl": 0,
  "fsl": 0,
  "sr": 0,
  "min_timeout": 10,
  "max_timeout": 60,
  "rank_param": { "max_continuous_failure": 3, "bak_rank_slice_num": 2 },
  "encrypt_key": {
    "key": "<key_str>",
    "algorithm_iv": "<iv_str>",
    "algorithm_mode": "CTR",
    "slice_size": 262144,
    "algorithm_bit": 128,
    "padding": "...",
    "key_version": "..."
  },
  "encrypt_key_list": []
}
```
- `sl` / `fsl` / `sr`: server-provided rate/throttle hints (bytes/sec and restrict ratio).
- For `bakurls` over HTTPS, append `&antdown=ssl` (`kernel.dll @ 0x1807554e0`).
- Direct download fallback (`kernel.dll @ 0x180769b80`):
  `GET https://d.pcs.baidu.com/rest/2.0/pcs/file?app_id=250528&method=download&check_blue=1&ec=1&path=<enc>&vip=<vip>&open_pflag=<0|1>&<kernel_suffix>`

### 8.2 HTTP Range Calculation

Ref: `kernel.dll @ 0x180aa7e10`.

Pieces are addressed on a `2 MiB` (`2,097,152 = 1 << 21`) grid:
```text
start = (piece_idx << 21) + sub_offset
end   = min(start + request_len - 1, file_size - 1)
```
```http
GET <cdn_url>
User-Agent: netdisk;P2SP;3.0.20.234;netdisk;8.11.2.101;PC;PC-Windows;10.0.22631;WindowsBaiduYunGuanJia
Range: bytes=<start>-<end>
```
Follow `302` redirects preserving `User-Agent` and `Range`.

### 8.3 Transit Slice Decryption Calculation (`encrypt == 1`)

Ref: `kernel.dll @ 0x1800e8e80` (dispatch), `0x1800e92d0` (`CTR`), `0x1800e9e70` (`CBC`), `0x1800ea0e0` (`CFB`), `0x181125a60` (`SHA256`).

When a URL entry has `encrypt == 1` (enabled by `eck=1`; pass `eck=0` to disable), the ciphertext is encrypted independently per `slice_size`-byte slice:

1. **Alignment:** Requests must start on a multiple of `slice_size` (`file_offset % slice_size == 0`). For an unaligned seek offset `pos`, request starting at `aligned = (pos // slice_size) * slice_size`, decrypt, and discard the first `pos - aligned` bytes.
2. **Per-slice key & IV derivation (raw binary SHA-256 bytes, NOT hex):**
   For each local offset `off = 0, slice_size, 2 * slice_size, ...` while `off < len(buf)`:
   ```text
   slice_idx  = (file_offset + off) // slice_size            // unsigned integer division
   chunk_len  = min(slice_size, len(buf) - off)

   key_digest = SHA256_raw(ascii(f"{encrypt_key.key}{slice_idx}"))          // 32 raw bytes
   iv_digest  = SHA256_raw(ascii(f"{encrypt_key.algorithm_iv}{slice_idx}")) // 32 raw bytes

   aes_key    = key_digest[0 : encrypt_key.algorithm_bit // 8]              // 16, 24, or 32 bytes
   aes_iv     = iv_digest[0 : 16]                                           // 16 bytes
   ```
3. **Cipher modes (`encrypt_key.algorithm_mode`):**
   - `"CTR"`: OpenSSL `CRYPTO_ctr128_encrypt` (AES-CTR with 128-bit big-endian counter initialized to `aes_iv`, `num = 0`, reset fresh per slice; supports arbitrary tail length `chunk_len < slice_size`).
   - `"CBC"`: AES-CBC decrypt (`AES_set_decrypt_key` + `AES_cbc_encrypt(..., AES_DECRYPT)`) with `aes_key` and `aes_iv`.
   - `"CFB"`: AES-CFB128 decrypt (`AES_set_encrypt_key` + `AES_cfb128_encrypt(..., AES_DECRYPT)`) with `aes_key` and `aes_iv`.

**Test Vector** (`key="mykey"`, `algorithm_iv="myiv"`, `algorithm_bit=128`, `slice_idx=0`):
- `aes_key` (16 raw bytes, hex): `40b88dc1d22c1b2c9a3bfbc36af2a111`
- `aes_iv` (16 raw bytes, hex): `144352d7ef44ef2c1ee5af37193ef4bb`

---

## 9. Sharing (`https://pan.baidu.com`)

| Operation | Method & Path | Parameters / Body | Ref |
|---|---|---|---|
| Create share | `POST /share/set` (or `/share/pset`) | `fid_list=[<fs_id>,...]&schannel=4&channel_list=[]&pwd=<4char>&period=<0\|1\|7\|30>&shorturl=1&public=<0\|1>&view_cnt=<int>&eflag_disable=true` | `core.asar @ 28545055`, `78730908` |
| Verify passcode | `POST /share/verify?surl=<shorturl>` | `pwd=<4char>` -> returns `randsk` (`BDCLND` cookie / `sekey`) | `core.asar @ 30849828` |
| List shared dir | `GET /share/list` | `shareid`, `uk`, `dir`, `page`, `num`, `sekey` | `core.asar` |
| Transfer (save) | `POST /share/transfer?shareid=<id>&from=<uk>&ondup=newcopy&async=1&sekey=<randsk>` | Form: `fsidlist=[<fs_id>,...]&path=<dest_dir>` | `browserengine.dll @ 0x180e3a110`, `core.asar @ 2290614`, `app.asar @ 43462863` |
| Poll transfer | `GET /share/taskquery?taskid=<id>` | Polled every `2000 ms` (max 15 attempts) | `core.asar @ 88255877`, `app.asar @ 43471687` |
| List my shares | `GET /share/record` | `page`, `num` | `core.asar @ 94674931` |
| Cancel shares | `POST /share/cancel` | `shareid_list=[<shareid>,...]` | `core.asar @ 94675331` |
| Web dlink | `POST /api/download`, `POST /api/sharedownload` | `fid_list`, `sign`, `timestamp`, `primaryid`, `extra` | `core.asar @ 88266197`, `88267623` |

---

## 10. Recycle Bin (`https://pan.baidu.com`)

| Operation | Method & Path | Parameters / Body | Ref |
|---|---|---|---|
| List | `GET /api/recycle/list` | `page`, `num`, `dir=/` | `core.asar @ 94675817` |
| Search | `GET /api/recycle/search` | `key`, `page`, `num` | `core.asar @ 96831028` |
| Restore | `POST /api/recycle/restore` | `fidlist=[<fs_id>,...]&async=1` | `core.asar @ 96833515` |
| Permanent delete | `POST /api/recycle/delete` | `fidlist=[<fs_id>,...]&async=1` | `core.asar @ 96832706` |
| Clear all | `POST /api/recycle/clear` | `async=1` | `core.asar @ 94676221` |

---

## 11. Offline Download (`https://pan.baidu.com/rest/2.0/services/cloud_dl`)

Ref: `core.asar @ 78734905`

| Method | `method=` Query Param | Parameters |
|---|---|---|
| `POST` | `add_task` | `source_url`, `save_path`, `selected_idx`, `file_sha1` |
| `GET` | `list_task` | `start`, `limit`, `status`, `need_task_info=1` |
| `GET` | `query_task` | `task_ids`, `op_type=1` |
| `POST` | `cancel_task` / `delete_task` / `clear_task` | `task_id` |

---

## 12. Enterprise & Shared Spaces

- **Enterprise (`cid != "0"`):** Prefix `/mid_enterprise_v2/` on `/api/{list,filediff,filemanager,filemetas,search,quota,categorylist,streaming,mediainfo,create,rapidupload,partcommit,getpartlist,taskquery,recycle/*,zipfile/*}` and pass `app_id=24029990&cid=<cid>` (`browserengine.dll @ 0x1805cfc20`, `bnusdk.dll @ 0x18028bd30`, `core.asar @ 96831028`).
- **OSTP Shared Spaces:** Use `app_id=118511220`, `/api/ostp/file/upload/create?a=commit` (`bnusdk.dll @ 0x18028bd30`), and `/mid_mucw/api/ostp/file/{list,move,copy,rename,recycle/*}` (`core.asar @ 94675412`).

---

## 13. Acceleration Tickets, Membership & Privileges (`https://pan.baidu.com`)

All endpoints below append the §3.3 common query suffix.

| Operation | Method & Path | Request Variables (Query / Body) | Response Fields | Ref |
|---|---|---|---|---|
| Query download speedup tickets | `POST /rest/2.0/membership/priviledge?method=query&type=16` | Query: `type=16` (`0x10` = download acceleration); Form body: `vip_type=<0\|1\|2>` | `can_buy`, `timestamp`, `priviledge_list[]` (contains `priviledge_id`), `speed_button_infos`, `base_speed`, `speed_percent` | `browserengine.dll @ 0x18092b3c0`, `0x18092aca0`, `0x18092b4f0` |
| Consume download speedup ticket | `GET /rest/2.0/membership/priviledge?method=consume&type=16&priviledge_id=<id>` | Query: `type=16`, `priviledge_id` (from query above) | `error_code`, `sub_code`, `pay_after_use`, `speed_ret.{timestamp, duration, token}` | `browserengine.dll @ 0x18092c8f0`, `0x18092ca20` |
| Query video privileges / tickets | `GET /rest/2.0/membership/privilege?method=query&type=28&status=0,1` | Query: `method=query`, `type=28` (video), `status=0,1` (unused/active); or `method=querybyid&type=28&fmd5=<md5>` | `data`, `recodes[]`, `fsid` | `browserengine.dll @ 0x18092dd00`, `0x18092ee40` |
| Query speed trial frequency cap | `GET /rest/2.0/membership/speeds/freqctrl?method=get&vip_type=<0\|1\|2>` | Query: `vip_type` (`0`=normal, `1`=VIP, `2`=SVIP) | `could_experience`, `freq_cnt`, `duration`, `button_infos`, `speedup_enable`, `experience_count`, `duration_time`, `tip_data` | `browserengine.dll @ 0x1805d6240`, `0x1809274e0` |
| Consume speed trial | `GET /rest/2.0/membership/speeds/freqctrl?method=consume` | Query: `method=consume` | `timestamp`, `token` | `browserengine.dll @ 0x180929ec0`, `0x180929fe0` |
| Membership user query | `GET /rest/2.0/membership/user?method=query` | Query: `method=query` | `product_infos[]`, `level_info`, `currenttime` (§5.3) | `browserengine.dll @ 0x181843fa8` |
| Feature privilege query / consume | `GET /rest/2.0/membership/user?method=privilegequery`, `POST ...?method=privilegeuse` | Query: `method=privilegequery\|privilegeuse`, `type` | Per-feature privilege quota & consumption | `BaiduNetdiskImageViewer.exe` |
| Membership status change poll | `GET /rest/2.0/membership/status?method=changequery&vip=<0\|1\|2>` | Query: `vip` | `data`, `change_list[]` (`user_vip_status`, `privilegecard_idle_download`, `user_volume`, `download_pri`, `file_transtorage_coupon`, `unzip_coupon`, `change_type`) | `browserengine.dll @ 0x180969680`, `0x1809697a0` |
| Product / guide config | `GET /rest/2.0/membership/product?method=<m>&sid=<int>` | `method=get\|guideconfig\|strategyguideconfig\|abconfig`, `sid`, optional `data`, `guide_mode=1`, `cid`, `tob_pkg=1` | `data`, `config_type` | `browserengine.dll @ 0x180928fc0`, `0x180967d20` |
| Video playback overspeed | `GET /api/account/getvideooverspeed`, `GET /api/account/reportvideooverspeed` | `app_id=250528`, `fmd5`, `sourcetype=0`, `ehps=0` (`reportvideooverspeed` adds optional `fsid`, `path`) | `isplay`, `overcount` | `browserengine.dll @ 0x1805e8840`, `0x1805e0e80` |
| Personal tickets & combos | `GET/POST /ticket/api/{list,getbindinfo,getallvalidcombos,gettrypackinfo,trypackage,cantryexperimucw,cantrymucwcombo}` | `tkappid` (`1` or `10000`), `taskid`, `sharedSpaceId`, `app_id` | Ticket / combo lists & trial status | `core.asar @ 827167`, `94674231` |
| Enterprise tickets & combos | `POST /mid_enterprise_v2/ticket/api/list`, `GET .../getcomboinfo`, `POST .../trycombo` | Query: `app_id=24029990`, `cid`; `list` POST body: `tkappid=10000[&package_type_list=[...]]`; `getcomboinfo` query: `tkappid=10000` | `data`, `package_list` / `combo_type` | `browserengine.dll @ 0x180965cf0`, `0x180966b50` |
| Shared space (`mid_mucw`) tickets | `GET/POST /mid_mucw/ticket/api/{mucwlist,getallpackages,allocatepack,allocaterecord}` | `tkappid`, `sharedSpaceId`, `package_type_list` | Shared space quota/speed pack allocation | `core.asar @ 94674231` |
| Mirror third-party video ticket | `POST /rest/2.0/mirror/ticket/thirdcreate?scene=pcvideo&timestamp=<ts>&sign=<sig>` | Query: `scene=pcvideo`, `timestamp`, `sign` (§3.7); Body: JSON (`Content-Type: application/json`) | `errno`, `error_code` | `browserengine.dll @ 0x180f21010`, `0x180f21530`, `0x180f21760` |

---

## 14. Additional Verified Signing & Non-HTTP Components

### 14.1 Device Report Signature (`POST /api/report/device`)

Ref: `util.dll @ 0x18004c0d0`, `0x18004c240`, `0x18004ba70`, `0x18007d720`.

- Mode `1` of the `util.dll` reporter computes lowercase hex RFC 2104 **HMAC-SHA1** using hardcoded key `"B8ec24caf34ef7227c66767d29ffd3fb"` (`REPORT_DEVICE_HMAC_KEY`):
  ```text
  sign = hex_lower(HMAC_SHA1(key=REPORT_DEVICE_HMAC_KEY, msg=f"{clienttype}{channel}{device_id}{timestamp}"))
  ```
- Form body fields: `sign` and `timestamp`. Implemented in `bdnd_core::crypto::compute_report_device_sign` and `bdnd_core::api::config::ConfigReportDevice`.

### 14.2 Subtitle Feedback (`POST /aitrans/feedback/add`)

Ref: `browserengine.dll @ 0x180ae37d0`, `core.asar:5239.js @ 407095`.

- Sent as a JSON body (`nodecodeURIComponent: true`) with fields `fsid`, `share_uk`, `group_id`, `msg_id`, `msg_uk`, `model_type` (`4`), `op_type` (`1`), `feedback_type` (comma-separated category IDs), and `feedback_content` (JSON string `{"content":"...","timestamp":<secs>}`). Implemented in `bdnd_core::api::ai::AiTransFeedbackAdd`.

### 14.3 Non-HTTP Push Socket & Bundled Extension

- **`channelpcsdk.dll` binary TCP push socket** (`sub_18001C930`): defaults to `agentchannel.api.duapp.com:5287` (HTTP/HTTPS control host `channel.api.duapp.com:443`, path `/rest/2.0/channel`), overridable via INI/config keys `httpsUrl`, `httpspath`, `socketServer`, `socketPort`, and `httpsPort`.
- **`netdisk-chrome-ext.crx`:** Manifest V3 extension whose `background.d0591844.js` / `popup.49fbeb31.js` call a strict subset of already-typed endpoints (`/api/analytics`, `/api/create`, `/api/gettemplatevariable`, `/api/loginStatus`, `/api/precreate`, `/api/rapidupload`, `/rest/2.0/pcs/file`, `/rest/2.0/pcs/superfile2`, `/rest/2.0/services/cloud_dl`, `/rest/2.0/xpan/file`, and `pcsdata.baidu.com`).

---

## 15. Complete Endpoint Catalog (All 710 Typed Endpoints)

For the exhaustive catalog of all **710** verified, typed HTTP API endpoints — 100% implemented as Rust `Endpoint` structs in `crates/bdnd-core/src/api/` (`0` cataloged-only entries remaining), plus an appendix documenting excluded non-API, alias, and dead URLs — see [ENDPOINTS_CATALOG.md](ENDPOINTS_CATALOG.md).
