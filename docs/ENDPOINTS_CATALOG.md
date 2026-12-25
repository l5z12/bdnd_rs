# Baidu Netdisk Desktop Client (v8.11.2.101) — Complete API Endpoint Catalog

Exhaustive catalog of **710** typed HTTP API endpoints — **100% implemented as Rust `Endpoint` structs in `crates/bdnd-core/src/api/` (`0` cataloged-only entries remaining)** — verified against IDA Pro 9.5 + Hex-Rays decompilation (`browserengine.dll`, `bnusdk.dll`, `kernel.dll`, `logonbd.dll`, `syncengine.dll`, `entsyncengine.dll`, `channelpcsdk.dll`, `dls.dll`, `image_edit_sdk.dll`, `localplayer.dll`, `vastplayer.dll`, `BaiduNetdiskImageViewer.exe`, `EntBaiduNetdiskImageViewer.exe`, `KernelUpdate.exe`, `minosagent.dll`, `SpeechSDK.dll`, `util.dll`) and Electron ASAR call-site analysis (`core.asar`, `app.asar`, `video_player.asar`).

For cryptographic signing (`rand`, `rand2`, `sign_key`, `devuid`, `logid`, `kernel_rand`, `sig`, `sapi_sig`, `pcs_adv_sign`, `activity_entry_rand`, `taskscore_token`, `thirdcreate` `sign`), headers, auth bootstrap, upload/download wire protocols, and verified test vectors, see [API_REFERENCE.md](API_REFERENCE.md).

Default host is `https://pan.baidu.com` unless an explicit host is shown.

## Common Request Variables & Value Provenance

Unless overridden by an endpoint's `TransportProfile` (`PanBootstrap`, `BnusdkPcs`, `PcsKernel`, `Passport`, `External`), desktop requests to `https://pan.baidu.com` append the common client query suffix (`clienttype=8&channel=<channel>&version=8.11.2.101&devuid=<devuid>&win64=1&rand=<rand>&time=<time>&rand2=<rand2>&vip=<vip>&vip_level=<vip_level>&logid=<logid>`, computed per [API_REFERENCE.md §3.3](API_REFERENCE.md#33-desktop-api-common-query-suffix-rand-rand2-logid)) and send `Cookie: BDUSS=<bduss>;STOKEN=<stoken>`.

| Variable | Value / How It Is Obtained |
|---|---|
| `app_id` | `250528` (personal), `24029990` (enterprise `mid_enterprise_v2`), `118511220` (OSTP shared space `mid_mucw`) |
| `appid` (DSS / APAAS) | `1981342` for `/rest/2.0/dss/*` push endpoints; `24029990` / org appid for `/apaas/1.0/*`; `277867` in `channelpcsdk.dll` |
| `cid` | Enterprise organization ID (`"0"` for personal account); returned by `/api/enterprise/organization/*` |
| `aps_thirdtoken` | Enterprise / APAAS third-party organization token |
| `tkappid` | Ticket system app ID, hardcoded `10000` (`browserengine.dll @ 0x180966b50`, `0x181844790`) |
| `bdstoken` | Session CSRF token from `POST /api/loginStatus` (`login_info.bdstoken`) or `GET /api/gettemplatevariable?fields=["bdstoken"]` |
| `uk` | 64-bit numeric Baidu user ID from `POST /api/account/uinfo?udr=1` or `POST /api/loginStatus` |
| `fsid` / `fs_id` / `fid` | 64-bit unique file/directory ID returned by `/api/list`, `/api/filemetas`, `/api/create`, `/api/search` |
| `fmd5` / `md5` | 32-char lowercase hex MD5 of file content |
| `vip` / `vip_type` | `0` = non-VIP, `1` = VIP, `2` = SVIP (computed from `GET /rest/2.0/membership/user?method=query`) |
| `priviledge_id` | Ticket/privilege identifier returned in `priviledge_list[]` by `POST /rest/2.0/membership/priviledge?method=query&type=16` |
| `device_id` / `device_token` | DSS push device credentials returned by `POST /rest/2.0/dss/device?method=register` |
| `sharedSpaceId` / `space_id` | OSTP / `mid_mucw` shared space identifier from `/ostp/sharedspace/member/getallsharedspaceinfo` |
| `shareid` / `surl` / `sekey` | Share ID, short URL slug, and passcode token `randsk` from `/share/pset` & `/share/verify` |
| `uploadid` | Per-file multipart upload session ID returned by `POST /api/precreate` |
| `cursor` / `page` / `num` / `start` / `limit` | Pagination tokens (`cursor="null"` for initial `/api/filediff`; 1-based `page` or 0-based `start` offset) |

## Category Summary

| Category | Typed Rust Endpoints |
|---|---:|
| [1. Authentication, Session & Anti-Abuse](#1.-authentication-session-anti-abuse) | 26 |
| [2. Acceleration Tickets, Membership & Privileges](#2.-acceleration-tickets-membership-privileges) | 41 |
| [3. Account, Quota, Settings & Certification](#3.-account-quota-settings-certification) | 34 |
| [4. PCS Upload & Download Transfer](#4.-pcs-upload-download-transfer) | 24 |
| [5. Personal File System, Search, Recycle Bin & Archives](#5.-personal-file-system-search-recycle-bin-archives) | 52 |
| [6. Sync Engine, Auto-Backup & Workspace Revisions](#6.-sync-engine-auto-backup-workspace-revisions) | 40 |
| [7. Sharing & Shared Directories](#7.-sharing-shared-directories) | 46 |
| [8. IM, Friends, Groups & Transfer Cards](#8.-im-friends-groups-transfer-cards) | 41 |
| [9. Offline Download (Cloud DL)](#9.-offline-download-cloud-dl) | 5 |
| [10. Video, Audio, Streaming & Subtitles](#10.-video-audio-streaming-subtitles) | 42 |
| [11. AI Features (Photo, Search, OCR, Notes, Translation, Docs)](#11.-ai-features-photo-search-ocr-notes-translation-docs) | 58 |
| [12. Knowledge Base & Wiki](#12.-knowledge-base-wiki) | 16 |
| [13. Enterprise Netdisk (`mid_enterprise_v2` / `entmain` / ACP)](#13.-enterprise-netdisk-mid_enterprise_v2-entmain-acp) | 91 |
| [14. OSTP / Multi-User Shared Spaces (`mid_mucw`)](#14.-ostp-multi-user-shared-spaces-mid_mucw) | 82 |
| [15. DSS Push, Remote Commands & Browser Invoker](#15.-dss-push-remote-commands-browser-invoker) | 31 |
| [16. Activities, Coins, Notifications & Recommendations](#16.-activities-coins-notifications-recommendations) | 20 |
| [17. Config, Updates, P2P Signaling, Risk & Telemetry](#17.-config-updates-p2p-signaling-risk-telemetry) | 61 |
| **Total** | **710** |

## 1. Authentication, Session & Anti-Abuse

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/account/uinfo` | POST | `AccountUinfo` | `pan-bootstrap` | `udr=1` | `avatar_url`, `baidu_name`, `errno`, `netdisk_name`, `uk`, `uname` | `core.asar @ 827167` |
| `/api/device/anticheck` | GET | `DeviceAntiCheck` | `pan-desktop` | — | `cheattype`, `cospace_exempt`, `device_num`, `errno`, `freezetime`, `hasauthed`, `hasmaindevice`, `ischeat`, `limit_device_num`, `needphoneauth`, `next_query`, `normal_device_num` ... | `browserengine.dll @ 0x1805c13c0, 0x1806ab1f0, 0x1806aacb0` |
| `/api/getcaptcha` | GET | `GetCaptcha` | `pan-desktop` | `prod` | `errno`, `vcode_img`, `vcode_str` | `browserengine.dll @ 0x181845920` |
| `/api/gettemplatevariable` | GET | `GetTemplateVariable` | `pan-desktop` | `fields` | `errno`, `result` | `app.asar @ 91117013` |
| `/api/loginStatus` | POST | `LoginStatus` | `pan-bootstrap` | — | `errno`, `login_info` | `core.asar @ 26343919` |
| `/api/pantoken` | POST | `PanToken` | `pan-desktop` | Form `u` | `auth_url`, `errno`, `url` | `browserengine.dll @ 0x180e4e810, 0x180e4eb80` |
| `/api/report/user` | POST | `ReportUser` | `pan-bootstrap` | Form `action` | `errno`, `uinfo` | `browserengine.dll @ 0x1805bd940, core.asar @ 26343919` |
| `/api/wechat/qrcode` | GET | `WechatQrCode` | `pan-bootstrap` | `width`, `clienttype`, `shorturl`, `pwd` | `error_code`, `error_msg`, `request_id` | `core.asar:2739.js @ 124769, 126105; core.asar:main.js @ 105627` |
| `https://openapi.baidu.com/oauth/2.0/token` | POST | `OAuthToken` | `external` | Form `grant_type`, Form `client_id`, Form `client_secret` | `access_token`, `expires_in` | `SpeechSDK.dll` |
| `https://passport.baidu.com/channel/unicast` | GET | `UnicastPoll` | `passport` | `tpl=netdisk`, `apiver=v3`, `client=windows`, `clientfrom=winsdk`, `callback`, `channel_id` | `channel_id`, `channel_v`, `errno` | `logonbd.dll @ 0x1803788f0` |
| `https://passport.baidu.com/v2/api/bdusslogin` | GET | `BdussLogin` | `passport` | `callback`, `tpl=netdisk`, `clientfrom=winsdk`, `client=windows`, `apiver=v3`, `display=pcsdk`, `bduss` | `bduss`, `errmsg`, `errno`, `ptoken`, `res`, `stoken`, `uid`, `username` | `logonbd.dll @ 0x1803792e0` |
| `https://passport.baidu.com/v2/api/getqrcode` | GET | `GetQrCode` | `passport` | `lp=pc`, `tpl=netdisk`, `client=windows`, `clientfrom=winsdk`, `callback` | `errno`, `imgurl`, `sign` | `logonbd.dll @ 0x180377e60` |
| `https://passport.baidu.com/v2/sapi/center/filluname` | POST | `SapiFillUname` | `passport` | Form `client`, Form `bduss`, Form `appid`, Form `tpl`, Form `username`, Form `clientid` | `errmsg`, `errno` | `logonbd.dll @ 0x180374b80, 0x18036b910` |
| `https://passport.baidu.com/v2/sapi/center/getuinfo` | POST | `SapiGetUinfo` | `passport` | Form `bduss`, Form `appid`, Form `tpl`, Form `sdk_version`, Form `windowsSdk` | `errmsg`, `errno` | `logonbd.dll @ 0x180373500, 0x18036fa10` |
| `https://passport.baidu.com/v2/sapi/getdpass` | POST | `SapiGetDpass` | `passport` | Form `username`, Form `countrycode`, Form `appid`, Form `tpl`, Form `lang`, Form `sdk_version`, Form `client`, Form `clientfrom`, Form `vcodestr`, Form `vcodesign`, Form `verifycode` | `errno`, `sdk`, `vcodesign`, `vcodestr` | `logonbd.dll @ 0x180377220, 0x180346d80` |
| `https://passport.baidu.com/v2/sapi/login` | POST | `SapiLogin` | `passport` | `ver=1.7.3.6`, `tpl`, Form `tpl`, Form `crypttype`, Form `cert_id`, Form `client`, Form `clientfrom`, Form `clientip`, Form `sdk_version`, Form `windowsSdk`, Form `supphttps`, Form `subpro`, Form `timestamp`, Form `userinfo`, Form `vcodestr`, Form `verifycode`, Form `winsdk_err` | `crypttype`, `errmsg`, `errno` | `logonbd.dll @ 0x18036cc20, 0x18037aae0, 0x18037bb40` |
| `https://passport.baidu.com/v3/login/api/auth/` | POST | `PassportAuth` | `passport` | Form `appid`, Form `bduss`, Form `ptoken`, Form `return_type`, Form `tpl`, Form `tpl_list`, Form `sig` | `errno`, `stoken_list` | `browserengine.dll @ 0x180296160 (logonbd.dll @ 0x180398bc0)` |
| `https://passport.baidu.com/v3/login/webloginauthtoken` | POST | `WebLoginAuthToken` | `passport` | Form `bduss`, Form `stoken`, Form `tpl`, Form `client` | `auth_url`, `errno`, `url` | `browserengine.dll @ 0x180709450` |
| `https://passport.baidu.com/v3/login/webloginauthtokenv2` | POST | `WebLoginAuthTokenV2` | `passport` | Form `bduss`, Form `stoken`, Form `u`, Form `tpl`, Form `client` | `auth_url`, `errno`, `url` | `browserengine.dll @ 0x180e4d370, 0x180e4dca0` |
| `https://passport.baidu.com/v3/security/api/windowssdkcheckupdate` | GET | `WindowsSdkCheckUpdate` | `passport` | `guid`, `tpl`, `version`, `sysinfo` | `errno`, `update`, `version` | `logonbd.dll @ 0x18039e4c0` |
| `https://passport.baidu.com/v3/security/sapi/setbdussloginflag` | POST | `SetBdussLoginFlag` | `passport` | Form `bduss`, Form `tpl`, Form `flag`, Form `time` | `errmsg`, `errno`, `request_id` | `logonbd.dll @ 0x180375830` |
| `https://passport.baidu.com/v3/security/securitygetcountrycode` | GET | `SecurityGetCountryCode` | `passport` | `needcn=1`, `appid`, `sdkversion` | `country`, `errno` | `logonbd.dll @ 0x180376700` |
| `https://passport.baidu.com/v3/ucenter/checkusername` | POST | `PassportCheckUsername` | `passport` | Form `tpl`, Form `appid`, Form `bduss`, Form `ptoken`, Form `username` | `errmsg`, `errno` | `logonbd.dll @ 0x180371190` |
| `https://sofire.baidu.com/netdisk/exkey` | POST | `SofireExKey` | `external` | JSON `payload` | `errno`, `ndut_fmt`, `skey`, `sttl` | `kernel.dll, sec_sdk.dll` |
| `https://wappass.baidu.com/static/appsapi/conf/winsdk.txt` | GET | `WappassWinsdkConfig` | `external` | — | `length`, `md5`, `url` | `logonbd.dll @ 0x18039ddc0` |
| `https://wappass.baidu.com/wp/login/proxy` | GET | `WappassLoginProxy` | `external` | — | `errmsg`, `errno` | `logonbd.dll @ 0x1803a0f40, 0x1803a1110` |

## 2. Acceleration Tickets, Membership & Privileges

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/account/getprivilege` | GET | `AccountGetPrivilege` | `pan-desktop` | `sourcetype` | `data`, `errno` | `core.asar:renderer.js (mod 685027.BzS, mod 922257.H9), 1468.js; video_player.asar` |
| `/api/account/getvideooverspeed` | GET | `GetVideoOverspeed` | `pan-desktop` | `app_id=250528`, `sourcetype=0`, `ehps=0`, `fmd5` | `errno`, `isplay`, `overcount` | `browserengine.dll @ 0x1805e8840` |
| `/api/account/reportvideooverspeed` | GET | `ReportVideoOverspeed` | `pan-desktop` | `app_id=250528`, `sourcetype=0`, `ehps=0`, `fmd5`, `fsid`, `path` | `errno`, `isplay`, `overcount` | `browserengine.dll @ 0x1805e0e80` |
| `/api/enterprise/organization/verifydownloadspeed` | GET | `EnterpriseVerifyDownloadSpeed` | `pan-desktop` | `app_id=24029990`, `cid` | `data`, `errno` | `core.asar:renderer.js (mod 606940.XH, mod 827167.D0), 8461.js` |
| `/mid_enterprise_v2/rest/2.0/membership/user` | GET | `EnterpriseMembershipUserQuery` | `pan-desktop` | `method` | `currenttime`, `error_code`, `reminder` | `core.asar:renderer.js (mod 926982.vO, mod 364042.YM), 9899.js` |
| `/mid_enterprise_v2/rest/2.0/membership/user/info` | GET | `EnterpriseMembershipUserInfoQuery` | `pan-desktop` | `method=query` | `errno`, `user_info` | `core.asar:renderer.js (mod 926982.am, mod 364042.M0), 9899.js` |
| `/mid_enterprise_v2/ticket/api/getallvalidcombos` | POST | `EnterpriseTicketGetAllValidCombos` | `pan-desktop` | Form `tkappid` | `data`, `errno` | `core.asar:renderer.js (mod 606940.Bb, mod 827167.EM)` |
| `/mid_enterprise_v2/ticket/api/getcomboinfo` | GET | `EnterpriseTicketComboInfo` | `pan-desktop` | `app_id=24029990`, `tkappid=10000`, `cid` | `combo_type`, `data`, `errno` | `browserengine.dll @ 0x180965e10` |
| `/mid_enterprise_v2/ticket/api/gettrypackinfo` | GET | `EnterpriseTicketGetTryPackInfo` | `pan-desktop` | `tkappid=10000`, `package_type` | `data`, `errno` | `core.asar:renderer.js (mod 606940.Un, mod 306037.Ob, mod 819023)` |
| `/mid_enterprise_v2/ticket/api/gettrythirdcomboinfo` | GET | `EnterpriseTryThirdComboInfo` | `pan-desktop` | `tkappid=10000`, `tryType` | `data`, `errno` | `core.asar:renderer.js (mod 917491.re, mod 910177)` |
| `/mid_enterprise_v2/ticket/api/list` | POST | `EnterpriseTicketList` | `pan-desktop` | `app_id=24029990`, `cid`, Form `tkappid`, Form `package_type_list` | `data`, `errno`, `package_list` | `browserengine.dll @ 0x180966b50, 0x180966d70` |
| `/mid_enterprise_v2/ticket/api/trycombo` | POST | `EnterpriseTicketTryCombo` | `pan-desktop` | Form `tkappid`, Form `app_id`, Form `cid`, Form `bdstoken` | `data`, `errno`, `show_msg` | `core.asar:renderer.js (mod 926982.Ko, mod 926982.as, mod 364042.Jc), 2739.js/3393.js/6134.js (mod 111835.bR), 9899.js` |
| `/mid_enterprise_v2/ticket/api/trypackage` | POST | `EnterpriseTicketTryPackage` | `pan-desktop` | Form `tkappid`, Form `package_type` | `data`, `errno` | `core.asar:renderer.js (mod 606940.zP, mod 306037.FE), 1868.js` |
| `/mid_mucw/ticket/api/mucwlist` | GET | `MucwTicketList` | `pan-desktop` | `tkappid=10000`, `sharedSpaceId`, `package_type_list` | `data`, `errno` | `core.asar:renderer.js (mod 471054.AM), 1468.js/1653.js/1746.js/316.js/5412.js/7345.js (mod 574429.G4)` |
| `/rest/2.0/membership/dxmqr/epic/query/pay` | GET | `MembershipDxmqrQueryPay` | `pan-desktop` | — | `PayStatus`, `error_code` | `core.asar:renderer.js (payment/request queryQrcodeOrder)` |
| `/rest/2.0/membership/guide` | POST | `MembershipGuide` | `pan-desktop` | Form `method`, Form `business_channel`, Form `rule_type`, Form `source` | `data`, `error_code` | `core.asar:renderer.js (mod 685027.l46, mod 581243, mod 644430); video_player.asar` |
| `/rest/2.0/membership/level` | GET | `MembershipLevelConfig` | `pan-desktop` | `method=config`, `config_type` | `data`, `error_code` | `core.asar:renderer.js (mod 685027.NPE, mod 248535.y8), 3219.js; video_player.asar` |
| `/rest/2.0/membership/notify` | GET | `MembershipNotifyOverdueCheck` | `pan-desktop` | `method=overduecheck` | `error_code`, `notify` | `core.asar:renderer.js (mod 685027.FTq), 7522.js; video_player.asar` |
| `/rest/2.0/membership/order` | GET | `MembershipOrderQuery` | `pan-desktop` | `method=query`, `business_no`, `country_code`, `only_value` | `error_code`, `pay_status` | `core.asar:renderer.js (mod 685027.k2F, payment/request queryPanOrder); video_player.asar` |
| `/rest/2.0/membership/priviledge` | GET | `ConsumeSpeedupTicket` | `pan-desktop` | `method=consume`, `type`, `priviledge_id` | `error_code`, `error_msg`, `pay_after_use`, `speed_ret`, `sub_code` | `browserengine.dll @ 0x18092c8f0, 0x18092ca20` |
| `/rest/2.0/membership/priviledge` | POST | `QuerySpeedupTickets` | `pan-desktop` | `method=query`, `type=16`, Form `vip_type` | `base_speed`, `big_file_size`, `can_buy`, `error_code`, `priviledge_list`, `speed_button_infos`, `speed_percent`, `timestamp` | `browserengine.dll @ 0x18092b3c0, 0x18092aca0, 0x18092b4f0` |
| `/rest/2.0/membership/privilege` | GET | `QueryVideoPrivilegeByMd5` | `pan-desktop` | `method=querybyid`, `type=28`, `fmd5` | `data`, `error_code`, `fsid`, `recodes` | `browserengine.dll @ 0x18092ee40` |
| `/rest/2.0/membership/privilege` | GET | `QueryVideoPrivileges` | `pan-desktop` | `method=query`, `type=28`, `status=0,1` | `data`, `error_code`, `fsid`, `recodes` | `browserengine.dll @ 0x18092dd00` |
| `/rest/2.0/membership/product` | GET | `MembershipProductAbConfig` | `pan-desktop` | `method=abconfig`, `cid`, `tob_pkg`, `sid`, `vip` | `data`, `errno` | `browserengine.dll @ 0x180967e40` |
| `/rest/2.0/membership/product` | GET | `MembershipProductGet` | `pan-desktop` | `method=get`, `cid`, `tob_pkg`, `source_from`, `auto_get_reward`, `product_id`, `sid` | `data`, `error_code`, `product_infos` | `core.asar:renderer.js (qr, s7), 9899.js; app.asar:node_modules/@baidu/netdisk-ai-draft/dist/aidraft.js` |
| `/rest/2.0/membership/product` | GET | `MembershipProductGuideConfig` | `pan-desktop` | `method`, `sid`, `data`, `guide_mode` | `data`, `errno` | `browserengine.dll @ 0x1805d2da0, 0x180928fc0, 0x180928f90, 0x180929390` |
| `/rest/2.0/membership/proxy/guide` | GET | `MembershipProxyGuide` | `pan-desktop` | `method`, `scene`, `business`, `service`, `only_value`, `flow_guidev3`, `country_code` | `data`, `error_code` | `core.asar:2484.js, renderer.js (mod 685027.qc4, mod 685027.Ejv); video_player.asar` |
| `/rest/2.0/membership/proxy/privilege` | GET | `MembershipProxyPrivilegeList` | `pan-desktop` | `method=list` | `data`, `error_code` | `core.asar:renderer.js (mod 685027.oFu), 7522.js; video_player.asar` |
| `/rest/2.0/membership/speeds/freqctrl` | GET | `FreqCtrlConsume` | `pan-desktop` | `method=consume` | `error_code`, `timestamp`, `token` | `browserengine.dll @ 0x180929ec0, 0x180929fe0` |
| `/rest/2.0/membership/speeds/freqctrl` | GET | `FreqCtrlGet` | `pan-desktop` | `method=get`, `vip_type` | `button_infos`, `could_experience`, `duration`, `error_code`, `freq_cnt` | `browserengine.dll @ 0x1805d6240, 0x1809274e0` |
| `/rest/2.0/membership/status` | GET | `MembershipStatusChangeQuery` | `pan-desktop` | `method=changequery`, `vip` | `change_list`, `data`, `download_pri`, `error_code`, `unzip_coupon`, `user_vip_status` | `browserengine.dll @ 0x180969680, 0x1809697a0` |
| `/rest/2.0/membership/user` | GET | `MembershipPrivilegeQuery` | `pan-desktop` | `method=privilegequery`, `privilege_id`, `business_channel`, `need_trial_info` | `error_code`, `privilege_list` | `BaiduNetdiskImageViewer.exe @ 0x1401305a0, 0x14012f9f0, 0x1401e7770, 0x1401e70f0; core.asar:2484.js, renderer.js` |
| `/rest/2.0/membership/user` | GET | `MembershipUserQuery` | `pan-desktop` | `method=query` | `currenttime`, `error_code`, `level_info`, `product_infos` | `browserengine.dll @ 0x181843fa8` |
| `/rest/2.0/membership/user` | POST | `MembershipPrivilegeUse` | `pan-desktop` | `method=privilegeuse`, Form `privilege_id`, Form `business_channel`, Form `op_id` | `error_code`, `free_count` | `BaiduNetdiskImageViewer.exe @ 0x14012fed0, 0x1401e7a20` |
| `/rest/2.0/membership/user/info` | GET | `MembershipUserInfoQuery` | `pan-desktop` | `method=query` | `errno`, `level_info`, `user_info`, `vip_type` | `browserengine.dll @ 0x180adfdf0` |
| `/rest/2.0/membership/util/dxmqr` | GET | `MembershipDxmqrGet` | `pan-desktop` | `method=get`, `size`, `urladdress` | `data`, `errno` | `core.asar:main.js, renderer.js (Pr); video_player.asar` |
| `/rest/2.0/mirror/ticket/thirdcreate` | POST | `ThirdTicketCreate` | `pan-desktop` | `scene=pcvideo`, `timestamp`, `sign`, JSON `body` | `data`, `errno`, `error_code` | `browserengine.dll @ 0x180f21010, 0x180f21530, 0x180f21760` |
| `/ticket/api/cantryexperimucw` | GET | `MucwCanTryExperiment` | `pan-desktop` | `tkappid=10000`, `sharedSpaceId` | `data`, `errno` | `core.asar:renderer.js (mod 471054.rJ, mod 568695.ag)` |
| `/ticket/api/cantrymucwcombo` | GET | `MucwCanTryCombo` | `pan-desktop` | `tkappid=10000`, `sharedSpaceId` | `data`, `errno` | `core.asar:renderer.js (mod 471054.Cd, mod 568695.yD), 574.js` |
| `/ticket/api/getbindinfo` | POST | `TicketGetBindInfo` | `pan-desktop` | `bdstoken`, Form `tkappid`, Form `activity_uk`, Form `activity_id` | `data`, `errno` | `core.asar:renderer.js (mod 917491.c), 3601.js (mod 382922.Il), 7611.js` |
| `/ticket/api/list` | POST | `TicketList` | `pan-desktop` | Form `tkappid`, Form `package_type_list` | `data`, `errno`, `package_list` | `core.asar:renderer.js (mod 685027.$9L, mod 606940.$9, mod 306037.J3), 9899.js; video_player.asar` |

## 3. Account, Quota, Settings & Certification

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/account/getdeviceswitch` | GET | `GetDeviceSwitch` | `pan-desktop` | `seg`, `switch` | `errno`, `list` | `browserengine.dll @ 0x180aea7e0` |
| `/api/account/getslider` | GET | `AccountGetSlider` | `pan-desktop` | — | `cate`, `errno`, `fav`, `utils` | `core.asar:renderer.js (mod 229601, o.vPn)` |
| `/api/account/setdeviceswitch` | GET | `SetDeviceSwitch` | `pan-desktop` | `seg`, `switch_on / switch_off` | `errno` | `browserengine.dll @ 0x180ae9a80` |
| `/api/account/setslider` | POST | `AccountSetSlider` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 229601, o.xAN)` |
| `/api/agreement/confirm/get` | GET | `AgreementConfirmGet` | `pan-desktop` | `ucid`, `id_type` | `data`, `errno` | `core.asar:renderer.js (mod 364042.l1); core.asar:9899.js` |
| `/api/agreement/confirm/set` | POST | `AgreementConfirmSet` | `pan-desktop` | Form `ucid`, Form `id_type` | `err_msg`, `errno` | `core.asar:renderer.js (mod 364042.hv); core.asar:9899.js` |
| `/api/certuser/checkcode` | GET | `CertUserCheckCode` | `pan-desktop` | `invitecode`, `consult_type` | `errno` | `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js` |
| `/api/certuser/finishguidetask` | POST | `CertUserFinishGuideTask` | `pan-desktop` | `cid`, JSON `class_code`, JSON `step_no` | `errno`, `show_msg` | `core.asar:renderer.js (mod 719860.J$); app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js` |
| `/api/certuser/get` | GET | `CertUserGet` | `pan-desktop` | — | `data`, `errno` | `browserengine.dll @ 0x180adfdf0` |
| `/api/certuser/getclasstable` | GET | `CertUserGetClassTable` | `pan-desktop` | `all`, `code` | `data`, `errno` | `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js` |
| `/api/certuser/getguidepresetfile` | GET | `CertUserGetGuidePresetFile` | `pan-desktop` | `cid`, `class_code`, `step_no` | `data`, `errno` | `core.asar:renderer.js @ 8397659 (mod 719860)` |
| `/api/certuser/getguidetask` | GET | `CertUserGetGuideTask` | `pan-desktop` | `cid` | `data`, `errno` | `core.asar:renderer.js @ 8397966 (mod 719860)` |
| `/api/certuser/register` | POST | `CertUserRegister` | `pan-desktop` | Form `company_name`, Form `op_telephone`, Form `verify_code`, Form `scale`, Form `class`, Form `invitecode`, Form `snsid`, Form `phone_from`, Form `req_source`, Form `product_type` | `data`, `errno`, `show_msg` | `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js` |
| `/api/certuser/renewal` | GET | `CertUserRenewal` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 827167.Q5, mod 606940.Hn); core.asar:9899.js` |
| `/api/certuser/restoreguidepresetfile` | POST | `CertUserRestoreGuidePresetFile` | `pan-desktop` | `cid`, `class_code`, `step_no` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 8397804 (mod 719860)` |
| `/api/certuser/setpopup` | GET | `CertUserSetPopup` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 827167.$u, mod 606940.HB); core.asar:9899.js` |
| `/api/certuser/switchguideclass` | POST | `CertUserSwitchGuideClass` | `pan-desktop` | `cid`, `class_code` | `errno`, `show_msg` | `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js` |
| `/api/flow/info` | GET | `FlowInfo` | `pan-desktop` | — | `data`, `errno` | `browserengine.dll @ 0x180937950` |
| `/api/jiancang/apply` | POST | `JiancangApply` | `pan-desktop` | Form `link` | `data`, `errno` | `core.asar:renderer.js (mod 167121.Db, o.Z86); core.asar:239.js` |
| `/api/jiancang/check` | POST | `JiancangCheck` | `pan-desktop` | Form `link` | `data`, `errno` | `core.asar:renderer.js (mod 167121.CU, o.$H5); core.asar:239.js` |
| `/api/jiancang/permissions` | POST | `JiancangPermissions` | `pan-desktop` | Form `need` | `data`, `errno` | `core.asar:renderer.js (mod 167121.fh, o.Lrf); core.asar:239.js` |
| `/api/jiancang/query` | POST | `JiancangQuery` | `pan-desktop` | Form `sk_id` | `data`, `errno` | `core.asar:renderer.js (mod 167121.zJ, o.dwR); core.asar:6472060` |
| `/api/mg/pcode/get` | GET | `PcodeGet` | `pan-desktop` | `mg_appid`, `mg_ak`, `pcode`, `scene`, `gid`, `invite_uk`, `invite_time`, `sign` | `data`, `errno` | `app.asar:@baidu/disk-im-c/components/addFriendDialog/panCode.js; service.js; core.asar:renderer.js` |
| `/api/mg/pcode/set` | GET | `PcodeSet` | `pan-desktop` | `mg_appid`, `mg_ak`, `mg_type`, `pdata`, `need_uk`, `pdata_format` | `data`, `errno` | `app.asar:@baidu/disk-im-c/components/addFriendDialog/service.js; controller.js` |
| `/api/user/getinfo` | GET | `UserGetInfo` | `pan-desktop` | `user_list`, `need_relation`, `need_selfinfo`, `need_boardinfo`, `need_secret_info` | `errno`, `records` | `app.asar:@baidu/disk-im-c/components/addFriendDialog/panCode.js; core.asar:renderer.js (mod 504128, o._yx)` |
| `/api/user/isHitCrowd` | GET | `UserIsHitCrowd` | `pan-desktop` | `bizType` | `data`, `errno`, `isHit` | `core.asar:renderer.js (mod 229601.c9, o.pxg); core.asar:2842.js` |
| `/api/usercenter/scoreaudiencesstatus` | GET | `UserCenterScoreAudiencesStatus` | `pan-desktop` | — | `enable`, `errno` | `core.asar:renderer.js (mod 229601.tx, o.ujX)` |
| `/mid_enterprise_v2/api/certuser/getcertpay` | GET | `CertUserGetCertPay` | `pan-desktop` | `app_id=24029990`, `cid` | `data`, `errno` | `core.asar:renderer.js (mod 926982.p5, mod 364042.ic)` |
| `/mid_enterprise_v2/api/certuser/querycode` | GET | `CertUserQueryCode` | `pan-desktop` | `app_id=24029990`, `cid` | `data`, `errno` | `core.asar:renderer.js (mod 926982.f6, mod 364042.hp)` |
| `/mid_enterprise_v2/api/quota` | POST | `EnterpriseQuota` | `pan-desktop` | `app_id=24029990`, `cid`, Form `safe_box` | `errno`, `sbox_total`, `sbox_used`, `total`, `used` | `browserengine.dll @ 0x180964d80, 0x180964eb0` |
| `/sbox/auth/lockbox` | GET | `SafeboxLock` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180b54510` |
| `/sbox/auth/unlockbox` | POST | `SafeboxUnlock` | `pan-desktop` | `prod=sbox_new`, `bioc`, `svcp_stk`, Form `passwd`, Form `vcode_input`, Form `vcode_str` | `errno`, `retry` | `browserengine.dll @ 0x180b55e90, 0x180b56930` |
| `/sbox/user/init` | POST | `SafeboxInit` | `pan-desktop` | Form `passwd` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180b53610, 0x180b53a70` |
| `/sbox/user/query` | POST | `SafeboxQuery` | `pan-desktop` | — | `dir`, `errno`, `init`, `mail`, `mobi` | `browserengine.dll @ 0x180b54da0, 0x180b54fb0` |

## 4. PCS Upload & Download Transfer

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/batch/getfilelist` | POST | `BatchGetFileList` | `bnusdk-pan` | Form `param` | `errno`, `file_res`, `uploadid` | `bnusdk.dll @ 0x18028c8c0, 0x1801e4b60, 0x1801f0110` |
| `/api/batch/getpartlist` | POST | `GetPartList` | `bnusdk-pan` | Form `path`, Form `part_list`, Form `uploadid`, Form `method` | `errno`, `part_list`, `request_id` | `bnusdk.dll @ 0x18028d9a0, 0x180220940, 0x180227a10` |
| `/api/batch/partcommit` | POST | `PartCommit` | `bnusdk-pan` | Form `part_info` | `errno`, `request_id` | `bnusdk.dll @ 0x18028d430, 0x18021fd20, 0x1802284d0` |
| `/api/batchcreate` | POST | `BatchCreateCommit` | `bnusdk-pan` | `a=commit`, Form `param` | `errno`, `file_res`, `uploadid` | `bnusdk.dll @ 0x180289ba0, 0x1801e3640` |
| `/api/batchprecreate` | POST | `BatchPrecreate` | `bnusdk-pan` | Form `param` | `errno`, `file_res`, `uploadid` | `bnusdk.dll @ 0x18028a160, 0x1801e55a0` |
| `/api/checkapl/download` | GET | `CheckAplDownload` | `pan-desktop` | `path` | `anti`, `errno`, `freezetime` | `browserengine.dll @ 0x1805c1980, 0x1806b0c50, 0x1806aef20, 0x1806afe00` |
| `/api/create` | POST | `CreateCommit` | `bnusdk-pan` | `a=commit`, Form `path`, Form `size`, Form `isdir`, Form `method`, Form `rtype`, Form `block_list`, Form `uploadid`, Form `local_ctime`, Form `local_mtime` | `ctime`, `errno`, `fs_id`, `md5`, `mtime`, `path`, `size` | `bnusdk.dll @ 0x18021df70, 0x18028bd30` |
| `/api/download` | POST | `WorkspaceApiDownload` | `pan-desktop` | `product_type=workspace`, Form `fidlist` | `dlink`, `errno` | `browserengine.dll @ 0x1805eff70` |
| `/api/precreate` | POST | `Precreate` | `bnusdk-pan` | Form `path`, Form `size`, Form `isdir`, Form `autoinit`, Form `method`, Form `rtype`, Form `block_list`, Form `content-md5`, Form `slice-md5`, Form `local_ctime`, Form `local_mtime` | `block_list`, `errno`, `return_type`, `uploadid` | `bnusdk.dll @ 0x180221570` |
| `/api/rapidupload` | POST | `RapidUpload` | `bnusdk-pan` | Form `path`, Form `content-length`, Form `autoinit`, Form `method`, Form `rtype`, Form `content-md5`, Form `slice-md5`, Form `local_ctime`, Form `local_mtime` | `errno`, `info` | `bnusdk.dll @ 0x180223ce0, 0x18028f250` |
| `/api/sharedownload` | POST | `ShareDownload` | `pan-desktop` | `start`, `limit`, `timestamp`, `sign` | `errno`, `list` | `browserengine.dll @ 0x1805e24a0, 0x1809788c0` |
| `/mid_enterprise_v2/api/download` | GET | `EnterpriseWorkspaceDownload` | `pan-desktop` | `product_type=workspace` | `dlink`, `errno` | `entsyncengine.dll @ 0x1800e9cf0` |
| `/mid_enterprise_v2/rest/2.0/pcs/file` | GET | `EnterprisePcsFileDownload` | `pan-desktop` | `app_id=24029990`, `method=download`, `check_blue=1`, `ec=1`, `path`, `cid`, `open_pflag` | `error_code`, `error_msg`, `request_id` | `browserengine.dll @ 0x1805ceb30` |
| `/rest/2.0/pcs/adv` | GET | `PcsAdv` | `pan-desktop` | `m`, `ot`, `sid`, `pid`, `uk`, `s`, `sk` | `err_code`, `task_status` | `core.asar::2484.js @ 18820, core.asar::1975.js, core.asar::3679.js, core.asar::renderer.js @ 6333392` |
| `/rest/2.0/pcs/adx` | GET | `PcsAdx` | `pan-desktop` | — | `data`, `errno` | `browserengine.dll @ 0x180adfdf0` |
| `https://d.pcs.baidu.com/rest/2.0/pcs/file` | GET | `LocateDownload` | `pcs-kernel` | `method=locatedownload`, `check_blue=1`, `es=1`, `esl=1`, `ant=1`, `ver=4.0`, `dtype=1`, `err_ver=1.0`, `path`, `app_id`, `ehps`, `eck`, `vip`, `open_pflag` | `bakurls`, `cid_p2p`, `client_ip`, `encrypt_key`, `encrypt_key_list`, `fsl`, `max_conn`, `max_timeout`, `min_timeout`, `rank_param`, `sl`, `slice_size` ... | `kernel.dll @ 0x180764450, 0x1807664b0, 0x1807554e0` |
| `https://d.pcs.baidu.com/rest/2.0/pcs/file` | GET | `LocateUpload` | `bnusdk-pcs` | `method=locateupload`, `esl=1`, `upload_version=2.0`, `x-enable-resume=1`, `ehps`, `app_id`, `uploadid`, `path` | `host`, `servers` | `bnusdk.dll @ 0x18028ce30, 0x180220400` |
| `https://d.pcs.baidu.com/rest/2.0/pcs/file` | GET | `PcsFileDownload` | `pcs-kernel` | `method=download`, `check_blue=1`, `ec=1`, `app_id`, `path`, `vip`, `open_pflag`, `fslimit`, `cid`, `product_type` | `error_code`, `error_msg`, `request_id` | `kernel.dll @ 0x180769b80, browserengine.dll @ 0x181843dc0, util.dll @ 0x18004de10, EntBaiduNetdiskImageViewer.exe @ 0x140026440` |
| `https://d.pcs.baidu.com/rest/2.0/pcs/file` | GET | `PcsFileStreaming` | `pcs-kernel` | `method=streaming`, `check_blue=1`, `ec=1`, `app_id`, `path`, `eck`, `ehps`, `open_pflag`, `cid` | `error_code`, `error_msg`, `request_id` | `kernel.dll` |
| `https://d.pcs.baidu.com/rest/2.0/pcs/file` | GET | `PcsUploadIp` | `bnusdk-pcs` | `method=uploadip`, `esl=1`, `with_port=1`, `with_protocol=1`, `app_id`, `ehps`, `cid` | `client_ip`, `errno`, `expire`, `server_tree`, `servers`, `sl` | `kernel.dll @ 0x18092225d` |
| `https://d.pcs.baidu.com/rest/2.0/pcs/superfile2` | POST | `Superfile2BatchUpload` | `bnusdk-pcs` | `method=batchupload`, `uploadid`, `partseq`, `product_type`, `wp_retry_num` | `md5`, `request_id` | `bnusdk.dll @ 0x18028a6d0, 0x1801df650` |
| `https://d.pcs.baidu.com/rest/2.0/pcs/superfile2` | POST | `Superfile2Upload` | `bnusdk-pcs` | `method=upload`, `x-enable-resume=1`, `path`, `uploadid`, `partseq`, `partoffset`, `app_id` | `md5`, `request_id` | `bnusdk.dll @ 0x18028f970, 0x1800852e0` |
| `https://pcs.baidu.com/rest/2.0/pcs/file` | POST | `PcsBatchDownload` | `bnusdk-pcs` | `method=batchdownload`, `app_id`, Form `method`, Form `zipcontent`, Form `zipname` | `error_code`, `error_msg`, `request_id` | `core.asar::renderer.js @ 13539, 14179, app.asar::node_modules/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js @ 146230` |
| `https://pcsdata.baidu.com/rest/2.0/pcs/thumbnail` | GET | `PcsThumbnailGenerate` | `pcs-kernel` | `method=generate`, `ec=1`, `app_id`, `path`, `quality`, `height`, `width`, `cid` | `error_code`, `error_msg` | `browserengine.dll @ 0x180942b20, core.asar::renderer.js @ 8238702, 8377996, video_player.asar::renderer.js @ 1653381` |

## 5. Personal File System, Search, Recycle Bin & Archives

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/categorylist` | GET | `CategoryList` | `pan-desktop` | `category`, `parent_path`, `recursion`, `page`, `num` | `errno`, `info` | `core.asar @ 78730300` |
| `/api/checkrepeated` | POST | `FsCheckRepeated` | `pan-desktop` | `cid`, Form `param` | `data`, `errno` | `core.asar:renderer.js#m738071, core.asar:1192.js#m121245` |
| `/api/dirsize` | GET | `FsDirSize` | `pan-desktop` | `async`, `list` | `errno`, `taskid` | `core.asar:main.js @ 72162, core.asar:renderer.js#m370998` |
| `/api/docol/exportstatus` | GET | `FsDocolExportStatus` | `pan-desktop` | — | `errno` | `core.asar:main.js @ 73241, video_player.asar:main.js @ 97962` |
| `/api/exportop` | POST | `FsExportOp` | `pan-desktop` | Form `op`, Form `export_id` | `errno` | `core.asar:main.js @ 69161, core.asar:2842.js @ 3217980` |
| `/api/exportstatus` | GET | `FsExportStatus` | `pan-desktop` | `export_id` | `data`, `errno` | `core.asar:main.js @ 69116, core.asar:2842.js @ 3215712` |
| `/api/file/tasklist` | GET | `FsFileTaskList` | `pan-desktop` | `taskid`, `cid` | `data`, `errno`, `show_msg` | `core.asar:renderer.js#m827167, core.asar:9899.js @ 906552` |
| `/api/fileappeal/add` | POST | `FileAppealAdd` | `pan-desktop` | Form `appeal_channel`, Form `files_info` | `errno`, `errno_file` | `browserengine.dll @ 0x180d53380, 0x180d53dd0` |
| `/api/filediff` | POST | `FileDiff` | `pan-desktop` | Form `cursor`, Form `c`, Form `action`, Form `block_list` | `cursor`, `entries`, `errno`, `has_more`, `reset` | `browserengine.dll @ 0x1805ce650, 0x1805ce836` |
| `/api/filemanager` | POST | `FileManager` | `pan-desktop` | `opera`, `async`, `onnest`, Form `filelist` | `errno`, `info`, `taskid` | `browserengine.dll @ 0x1805cdf60, core.asar @ 88246100` |
| `/api/filemetas` | POST | `FileMetas` | `pan-desktop` | Form `dlink`, Form `thumb`, Form `extra`, Form `blocks`, Form `target / fsids` | `errno`, `info` | `browserengine.dll @ 0x1805d0340, core.asar @ 94675024` |
| `/api/filesgetbyaction` | GET | `FsFilesGetByAction` | `pan-desktop` | `action_type`, `page`, `num` | `errno`, `has_more`, `list` | `core.asar:1930.js @ 12769, 73952` |
| `/api/fullsearch` | GET | `FsFullSearch` | `pan-desktop` | `is_all`, `key`, `query`, `category`, `path`, `page`, `num`, `tag_id`, `start_time`, `end_time` | `errno`, `list` | `core.asar:renderer.js @ 8405793, core.asar:1857.js#m22005, core.asar:6780.js @ 375431` |
| `/api/garbagedelete` | POST | `GarbageDelete` | `pan-desktop` | Form `type`, Form `check`, Form `onekey`, Form `filelist`, Form `taskid` | `delete_id`, `errno`, `status` | `browserengine.dll @ 0x180d547e0, 0x180d55c90` |
| `/api/garbageguid` | POST | `GarbageGuide` | `pan-desktop` | Form `filelist` | `errno`, `guid` | `browserengine.dll @ 0x180d56a30, 0x180d574b0` |
| `/api/garbagelist` | POST | `GarbageList` | `pan-desktop` | Form `taskid`, Form `type`, Form `start`, Form `limit` | `errno`, `info`, `list` | `browserengine.dll @ 0x180d580a0, 0x180d588a0` |
| `/api/garbagescan` | POST | `GarbageScan` | `pan-desktop` | Form `dir`, Form `type`, Form `cancel`, Form `taskid` | `errno`, `start_time`, `taskid` | `browserengine.dll @ 0x180d59990, 0x180d5a3a0` |
| `/api/garbagetaskquery` | POST | `GarbageTaskQuery` | `pan-desktop` | Form `type`, Form `option`, Form `taskid` | `errno`, `info`, `progress`, `status` | `browserengine.dll @ 0x180d5b1c0, 0x180d5bbc0` |
| `/api/list` | GET | `ListDir` | `pan-desktop` | `dir`, `order`, `desc`, `start`, `limit`, `showempty` | `errno`, `list` | `browserengine.dll @ 0x1805cfc20` |
| `/api/picviewlist` | POST | `FsPicViewList` | `pan-desktop` | `desc=1`, `order=time`, `page`, `limit`, `total_a`, `total_b`, `hsmore_type`, Form `path` | `errno` | `BaiduNetdiskImageViewer.exe @ 0x14007e9b0` |
| `/api/quota` | GET | `Quota` | `pan-desktop` | `checkfree`, `checkexpire` | `errno`, `expire`, `free`, `total`, `used` | `browserengine.dll @ 0x181845c20` |
| `/api/recycle/clear` | POST | `RecycleClear` | `pan-desktop` | Form `async` | `errno`, `taskid` | `core.asar @ 94676221` |
| `/api/recycle/delete` | POST | `RecycleDelete` | `pan-desktop` | Form `fidlist`, Form `async` | `errno`, `taskid` | `core.asar @ 96832706` |
| `/api/recycle/list` | GET | `RecycleList` | `pan-desktop` | `dir`, `page`, `num` | `errno`, `list` | `core.asar @ 94675817` |
| `/api/recycle/restore` | POST | `RecycleRestore` | `pan-desktop` | Form `fidlist`, Form `async` | `errno`, `taskid` | `core.asar @ 96833515` |
| `/api/recycle/search` | GET | `RecycleSearch` | `pan-desktop` | `key`, `page`, `num` | `errno`, `list` | `core.asar @ 96831028` |
| `/api/resource/prefetch` | POST | `ResourcePrefetch` | `pan-desktop` | JSON `payload` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1802ff850` |
| `/api/revision/list` | GET | `RevisionList` | `pan-desktop` | `path`, `desc`, `app_id`, `clienttype` | `data`, `errno` | `core.asar:main.js @ 73349, core.asar:renderer.js#m229601, core.asar:2842.js @ 3324550` |
| `/api/revision/revert` | POST | `RevisionRevert` | `pan-desktop` | Form `path`, Form `revision`, Form `type`, Form `dir` | `errno` | `core.asar:main.js @ 73396, core.asar:renderer.js#m229601, core.asar:6189.js @ 88182` |
| `/api/search` | GET | `SearchFiles` | `pan-desktop` | `recursion`, `key`, `page`, `num`, `dir`, `category` | `errno`, `has_more`, `list` | `browserengine.dll @ 0x1805d183e` |
| `/api/tag/get` | POST | `FsTagGet` | `pan-desktop` | JSON `file_list`, JSON `method`, JSON `realtime`, JSON `from` | `data`, `errno` | `core.asar:main.js @ 74034, core.asar:renderer.js#m56541, core.asar:8642.js @ 1458020` |
| `/api/taskquery` | GET | `TaskQuery` | `pan-desktop` | `taskid`, `app_id` | `errno`, `status`, `task_errno` | `browserengine.dll @ 0x181845b80, 0x1804ba3b0` |
| `/api/unisearch` | POST | `UniSearch` | `pan-desktop` | `stream=0`, `scene=mainsearch_aisearch_comprehensive`, `query`, `cid`, `auto`, `app_id`, `dir`, `category`, JSON `dirs`, JSON `is_share` | `errno`, `has_more`, `list` | `browserengine.dll @ 0x1804a6d90, 0x1804a6ad0, 0x1804a68e0` |
| `/api/v2/categorylist` | GET | `CategoryListV2` | `pan-desktop` | `category`, `page`, `num`, `parent_path`, `recursion` | `errno`, `list` | `browserengine.dll @ 0x1818432b8, 0x180494ee0` |
| `/api/zipfile/copy` | POST | `ZipFileCopy` | `pan-desktop` | Form `path`, Form `subpath`, Form `topath`, Form `type`, Form `cid`, Form `passwd`, Form `size`, Form `isdir`, Form `block_list`, Form `method` | `errno`, `taskid` | `core.asar:main.js @ 69436, core.asar:5212.js @ 43265, core.asar:8697.js @ 55171` |
| `/api/zipfile/list` | POST | `ZipFileList` | `pan-desktop` | Form `path`, Form `subpath`, Form `start`, Form `limit`, Form `cid`, Form `passwd`, Form `size`, Form `isdir`, Form `block_list`, Form `method` | `errno`, `list`, `taskid`, `total` | `core.asar:main.js @ 69391, core.asar:5212.js @ 46129, core.asar:8697.js @ 56003` |
| `/mid_enterprise_v2/api/recycle/delete` | POST | `RecycleEnterpriseDelete` | `pan-desktop` | Form `fidlist`, Form `async`, Form `bdstoken` | `errno`, `show_msg`, `taskid` | `core.asar:renderer.js @ 8408415, core.asar:8122.js @ 213365` |
| `/mid_enterprise_v2/api/recycle/restore` | POST | `RecycleEnterpriseRestore` | `pan-desktop` | Form `fidlist`, Form `async`, Form `bdstoken` | `errno`, `show_msg`, `taskid` | `core.asar:renderer.js @ 8409224, core.asar:8122.js @ 212571` |
| `/mid_enterprise_v2/api/recycle/search` | POST | `RecycleEnterpriseSearch` | `pan-desktop` | Form `key`, Form `table_type`, Form `cid` | `can_complete_delete`, `errno`, `list`, `truncated` | `core.asar:renderer.js @ 8406737, core.asar:8122.js @ 204780` |
| `/mid_enterprise_v2/api/zipfile/copy` | POST | `ZipFileEnterpriseCopy` | `pan-desktop` | Form `path`, Form `subpath`, Form `topath`, Form `type`, Form `cid`, Form `passwd`, Form `size`, Form `isdir`, Form `block_list`, Form `method` | `errno`, `taskid` | `core.asar:main.js @ 70720, core.asar:5212.js @ 43265, core.asar:8697.js @ 55171` |
| `/mid_enterprise_v2/api/zipfile/list` | POST | `ZipFileEnterpriseList` | `pan-desktop` | Form `path`, Form `subpath`, Form `start`, Form `limit`, Form `cid`, Form `passwd`, Form `size`, Form `isdir`, Form `block_list`, Form `method` | `errno`, `list`, `taskid`, `total` | `core.asar:main.js @ 70656, core.asar:5212.js @ 46129, core.asar:8697.js @ 56003` |
| `/mid_mucw/api/taskquery` | GET | `FsMucwTaskQuery` | `pan-desktop` | `taskid`, `sharedSpaceId`, `app_id` | `errno`, `progress`, `status`, `task_errno` | `core.asar:renderer.js @ 6300482, core.asar:1857.js#m606583` |
| `/recent/delete` | POST | `RecentDelete` | `pan-desktop` | Form `clear`, Form `id_list` | `errno` | `browserengine.dll @ 0x180b0a0f0, 0x180b0aae0` |
| `/recent/diff` | POST | `RecentDiff` | `pan-desktop` | Form `cursor` | `addlist`, `cursor`, `dellist`, `detailcount`, `displaycount`, `errno`, `hasmore` | `browserengine.dll @ 0x180b0b9b0, 0x180b0be90` |
| `/recent/list` | POST | `RecentList` | `pan-desktop` | Form `id_list`, Form `need_detail` | `detailcount`, `displaycount`, `errno`, `hasmore`, `list` | `browserengine.dll @ 0x180b0d3e0, 0x180b0dce0` |
| `/recent/listv2` | GET | `FsRecentListV2` | `pan-desktop` | `limit`, `start`, `pageSize`, `is_direct`, `source`, `new_recent_preview`, `recent_checksign`, `scene`, `timestamp`, `cursor` | `errno`, `list` | `core.asar:main.js @ 72823, core.asar:renderer.js#m229601, core.asar:2842.js @ 2963301` |
| `/recent/report` | POST | `RecentReport` | `pan-desktop` | Form `detail` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180b0ead0, 0x180b0fa30` |
| `/recent/video/delete` | POST | `RecentVideoDelete` | `pan-desktop` | Form `clear`, Form `fsid_list` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180b102d0, 0x180b10c20` |
| `/recent/video/list` | POST | `RecentVideoList` | `pan-desktop` | Form `need_detail`, Form `duration` | `detailcount`, `displaycount`, `errno`, `hasmore`, `list` | `browserengine.dll @ 0x180b115a0, 0x180b11750` |
| `/update/v2/lasttransferpath` | GET | `UpdateV2LastTransferPath` | `pan-desktop` | `scene_type=share`, `sourcetype`, `channel`, `app_version` | `data`, `errmsg`, `errno` | `core.asar:main.js @ 77205, core.asar:renderer.js#m504128, core.asar:1468.js @ 341773` |
| `/update/v2/resetRecords` | POST | `UpdateV2ResetRecords` | `pan-desktop` | Form `data` | `errno` | `core.asar:main.js @ 72916, core.asar:renderer.js#m229601, core.asar:4987.js @ 179456` |
| `/update/v2/updatelist` | POST | `UpdateV2List` | `pan-desktop` | Form `page`, Form `limit` | `data`, `errno` | `core.asar:main.js @ 72866, core.asar:renderer.js#m229601, core.asar:2842.js @ 2964173` |

## 6. Sync Engine, Auto-Backup & Workspace Revisions

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/backupcenter/info` | POST | `BackupCenterInfo` | `pan-desktop` | `app_id`, Form `device_id`, Form `need_aggr` | `data`, `errno` | `core.asar:renderer.js (mod 542908, mod 685027.iPn)` |
| `/api/backupcenter/list` | POST | `BackupCenterList` | `pan-desktop` | `app_id`, Form `page`, Form `num` | `data`, `errno` | `browserengine.dll @ 0x180ca7fd0, 0x180ca82e0` |
| `/api/backupcenter/report` | POST | `BackupCenterReport` | `pan-desktop` | `app_id`, Form `device_id`, Form `device_name`, Form `switch`, Form `path_list` | `data`, `errno` | `browserengine.dll @ 0x180ca6920, 0x180ca75c0` |
| `/api/backupquota/check` | GET | `BackupQuotaCheck` | `pan-desktop` | — | `backup_total`, `backup_used`, `errno`, `is_vip` | `browserengine.dll @ 0x1805bf020, 0x180ca60f0, 0x180ca5a10` |
| `/api/filediffcheck` | POST | `FileDiffCheck` | `pan-desktop` | `appid`, `cursor`, `count`, `agver`, `md5`, `path`, `deviceid` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1804aeee0, 0x1804af680` |
| `/api/filefullcheck` | POST | `FileFullCheck` | `pan-desktop` | `agver=0`, `appid`, `cursor`, `count`, `filekey`, `deviceid` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1804b01e0, 0x1804b0860` |
| `/ent/workspace/check/fingerprintcheck` | POST | `EntWorkspaceFingerprintCheck` | `pan-desktop` | — | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `entsyncengine.dll @ 0x1800ea9b0, 0x180280950` |
| `/ent/workspace/check/fullcheck` | POST | `EntWorkspaceFullCheck` | `pan-desktop` | — | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `entsyncengine.dll @ 0x1800eadf0, 0x1802816c0` |
| `/ent/workspace/revision/diffrevision` | POST | `EntWorkspaceDiffRevision` | `pan-desktop` | `product_type=workspace`, Form `r2`, Form `r1`, Form `path`, Form `start`, Form `limit`, Form `ignore_del_v2` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `entsyncengine.dll @ 0x1800ea130, 0x18027b4c0, 0x18027ba30` |
| `/ent/workspace/revision/headrevision` | GET | `EntWorkspaceHeadRevision` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `entsyncengine.dll @ 0x1800eb230, 0x180279d10` |
| `/ent/workspace/revision/listrevision` | GET | `EntWorkspaceListRevision` | `pan-desktop` | `cid`, `path` | `data`, `errno`, `show_msg` | `core.asar:6678.js; core.asar:renderer.js (mod 926982.NO)` |
| `/ent/workspace/revision/revertrevision` | GET | `EntWorkspaceRevertRevision` | `pan-desktop` | `cid`, `path`, `fs_id`, `revision`, `size`, `ondup`, `type` | `errmsg`, `errno`, `request_id` | `core.asar:6678.js; core.asar:renderer.js (mod 926982.v5)` |
| `/ent/workspace/sync/addalreadylogs` | POST | `EntWorkspaceSyncAddAlreadyLogs` | `pan-desktop` | `cid`, `uk`, Form `logslist` | `errmsg`, `errno`, `request_id` | `entsyncengine.dll @ 0x1800e7700, 0x180277920` |
| `/ent/workspace/sync/alreadylog` | GET | `EntWorkspaceSyncAlreadyLog` | `pan-desktop` | `page`, `num`, `device_addr` | `errmsg`, `errno`, `request_id` | `entsyncengine.dll` |
| `/ent/workspace/sync/checkmembers` | GET | `EntWorkspaceSyncCheckMembers` | `pan-desktop` | `cid`, `fs_ids`, `uks` | `data`, `errno` | `core.asar:9899.js; core.asar:renderer.js (mod 41285.Dw, mod 606940.mU)` |
| `/ent/workspace/sync/list` | GET | `EntWorkspaceSyncList` | `pan-desktop` | `sync_status=1`, `device_addr` | `errmsg`, `errno`, `request_id` | `entsyncengine.dll @ 0x1800e8e10` |
| `/ent/workspace/sync/members` | GET | `EntWorkspaceSyncMembers` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:main.js @ 72251; core.asar:renderer.js @ 6329680 (co_get_sync_members)` |
| `/ent/workspace/sync/set` | POST | `EntWorkspaceSyncSet` | `pan-desktop` | `device_name`, `device_addr`, Form `paths`, Form `sync_status`, Form `uk`, Form `behavior` | `errmsg`, `errno`, `request_id` | `entsyncengine.dll @ 0x1800e9810, 0x180372fc0` |
| `/ent/workspace/sync/userquery` | GET | `EntWorkspaceUserQuery` | `pan-desktop` | — | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `entsyncengine.dll @ 0x1800ec650` |
| `/mid_enterprise_v2/api/filediff` | POST | `EnterpriseFileDiff` | `pan-desktop` | `app_id=24029990`, `block_list=1`, `cid`, Form `cursor`, Form `action`, Form `path` | `cursor`, `data`, `entries`, `errno`, `has_more`, `reset` | `browserengine.dll @ 0x1804b13d0, 0x1805af0c0, 0x1804b2cb0` |
| `/workspace/behaviorcard` | GET | `WorkspaceBehaviorCard` | `pan-desktop` | `has_set_dir` | `data`, `errno` | `core.asar:renderer.js (mod 248535.ni, mod 680377, mod 685027.PC_); core.asar:2842.js` |
| `/workspace/behaviorlist` | GET | `WorkspaceBehaviorList` | `pan-desktop` | `product=workspace`, `bdstoken` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f1d30` |
| `/workspace/completetask` | GET | `WorkspaceCompleteTask` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 248535.MG, mod 685027.JTg); core.asar:3219.js; core.asar:8296.js` |
| `/workspace/diffrevision` | GET | `WorkspaceDiffRevision` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f03b0` |
| `/workspace/filediff` | POST | `WorkspaceFileDiff` | `pan-desktop` | `block_list=1`, `product_type=workspace`, Form `cursor`, Form `action` | `cursor`, `data`, `entries`, `errno`, `has_more`, `reset` | `browserengine.dll @ 0x1804b13d0, 0x1804b2cb0` |
| `/workspace/fileversion` | GET | `WorkspaceFileVersion` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f0c30, entsyncengine.dll @ 0x180833138` |
| `/workspace/fingerprintcheck` | GET | `WorkspaceFingerprintCheck` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f1070` |
| `/workspace/flowinfoquery` | GET | `WorkspaceFlowInfoQuery` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f22a0, entsyncengine.dll @ 0x1808330d0` |
| `/workspace/folderrevisionlist` | GET | `WorkspaceFolderRevisionList` | `pan-desktop` | `product_type=workspace`, `path`, `page`, `page_size`, `fsid` | `data`, `errno` | `core.asar:renderer.js (mod 248535.wh, mod 685027.GSx); core.asar:3219.js` |
| `/workspace/folderrevisionrevert` | POST | `WorkspaceFolderRevisionRevert` | `pan-desktop` | Form `revision_id`, Form `revision`, Form `path`, Form `fsid`, Form `product_type` | `data`, `errno` | `core.asar:renderer.js (mod 248535.Wi, mod 685027.RL6); core.asar:6189.js` |
| `/workspace/folderrevisionsave` | POST | `WorkspaceFolderRevisionSave` | `pan-desktop` | Form `path`, Form `fsid`, Form `source`, Form `product_type` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 248535.AU, mod 685027.PDy); core.asar:9124.js` |
| `/workspace/fullcheck` | GET | `WorkspaceFullCheck` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f14b0` |
| `/workspace/getmetainfo` | POST | `WorkspaceGetMetaInfo` | `pan-desktop` | `app_id`, Form `fidlist`, Form `type` | `errmsg`, `errno`, `request_id` | `entsyncengine.dll @ 0x1800eb670, 0x180281f10` |
| `/workspace/headrevision` | GET | `WorkspaceHeadRevision` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f18f0` |
| `/workspace/increasecommit` | POST | `WorkspaceIncreaseCommit` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805c2e70, 0x1808d6050` |
| `/workspace/revisionlist` | GET | `WorkspaceRevisionList` | `pan-desktop` | `product_type=workspace`, `path`, `desc` | `data`, `errno` | `core.asar:renderer.js (mod 248535.Qw, mod 685027.GtN); core.asar:3219.js` |
| `/workspace/revisionrevert` | GET | `WorkspaceRevisionRevert` | `pan-desktop` | `product_type=workspace`, `type=new`, `ondup=fail`, `fsid`, `revision`, `path` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 248535.O3, mod 685027.f3V); core.asar:3219.js; core.asar:6189.js` |
| `/workspace/setsyncpath` | GET | `WorkspaceSetSyncPath` | `pan-desktop` | `path` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 248535.q2, mod 685027.XRR); core.asar:3219.js` |
| `/workspace/tasklist` | GET | `WorkspaceTaskList` | `pan-desktop` | `task_type_list` | `data`, `errno` | `core.asar:renderer.js (mod 248535.Sc, mod 685027.zWq); core.asar:3219.js; core.asar:8296.js` |
| `/workspace/userquery` | GET | `WorkspaceUserQuery` | `pan-desktop` | `product_type=workspace` | `data`, `errno`, `has_more`, `list`, `max_revision`, `reset`, `start` | `browserengine.dll @ 0x1805f26e0` |

## 7. Sharing & Shared Directories

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/apaas/1.0/share/recordinfo` | GET | `ApaasShareRecordInfo` | `pan-desktop` | `product`, `appid`, `aps_thirdtoken` | `data`, `errno` | `core.asar/renderer.js @ 8408602, core.asar/6254.js @ 384365` |
| `/apaas/1.0/share/retention/publish` | POST | `ApaasShareRetentionPublish` | `pan-desktop` | `appid=24029990`, `aps_thirdtoken`, `auto_follow_enterprise`, `retention_preview_disable`, Form `period`, Form `fsid_list` | `data`, `errno` | `core.asar/renderer.js @ 8402303, 8408714, core.asar/2739.js @ 116254` |
| `/apaas/1.0/share/snsvcode/send` | POST | `ApaasShareSnsVcodeSend` | `pan-desktop` | `appid`, `aps_thirdtoken`, `bdstoken`, `dp-logid`, Form `busno`, Form `phone`, Form `phone_from` | `errmsg`, `errno`, `request_id` | `app.asar/node_modules/@baidu/enterprise-components/dist/web-component/enterprise-components-wc.umd.cjs @ 1049994` |
| `/api/sharetag/query` | GET | `ShareTagQuery` | `pan-desktop` | `sign` | `errmsg`, `errno`, `request_id` | `core.asar/main.js @ 76579, core.asar/renderer.js @ 6313285, video_player.asar/main.js @ 100398` |
| `/api/shorturlinfo` | GET | `ShortUrlInfo` | `pan-desktop` | `root=1`, `shorturl` | `errno`, `list`, `shareid`, `uk` | `browserengine.dll @ 0x180e36950` |
| `/basembox/group/multisearch` | GET | `GroupMultiSearch` | `pan-desktop` | `type=2`, `key_word`, `sign` | `children`, `cluster`, `cluster_end`, `cluster_start`, `errno`, `ptype`, `result` | `browserengine.dll @ 0x180db2eb0, 0x180db5930` |
| `/fcbnote/share/create` | POST | `FcbNoteShareCreate` | `pan-desktop` | Form `nfsid` | `data`, `errno` | `core.asar/main.js @ 77060, core.asar/4451.js @ 20250, video_player.asar/renderer.js @ 1561128` |
| `/fcbnote/share/establish` | POST | `FcbNoteShareEstablish` | `pan-desktop` | Form `nfsid`, Form `to` | `data`, `errno` | `core.asar/main.js @ 77110, core.asar/4451.js @ 19655, video_player.asar/renderer.js @ 1561169` |
| `/mid_enterprise_v2/api/enterprise/sharedir/adduser` | POST | `EntShareDirAddUser` | `pan-desktop` | `app_id`, `cid`, Form `cid`, Form `app_id`, Form `path`, Form `uks` | `err_msg`, `errno` | `core.asar/renderer.js @ 8405407, core.asar/9899.js @ 712768` |
| `/mid_enterprise_v2/api/enterprise/sharedir/batchadduser` | POST | `EntShareDirBatchAddUser` | `pan-desktop` | Form `fs_ids`, Form `paths`, Form `permit_list`, Form `uks` | `err_msg`, `errno` | `core.asar/9899.js @ 1014529, 1025668` |
| `/mid_enterprise_v2/api/enterprise/sharedir/batchdeluser` | POST | `EntShareDirBatchDelUser` | `pan-desktop` | Form `fs_ids`, Form `paths`, Form `permit_list`, Form `permit_type`, Form `permit_object`, Form `uks` | `err_msg`, `errno` | `core.asar/9899.js @ 1014580, 1025323` |
| `/mid_enterprise_v2/api/enterprise/sharedir/deluser` | POST | `EntShareDirDelUser` | `pan-desktop` | `cid`, `app_id`, Form `cid`, Form `app_id`, Form `path`, Form `permit_type`, Form `permit_object` | `err_msg`, `errno` | `core.asar/renderer.js @ 8405381, core.asar/9899.js @ 713174` |
| `/mid_enterprise_v2/api/enterprise/sharedir/getuser` | GET | `EntShareDirGetUser` | `pan-desktop` | `cid`, `app_id`, `path` | `errno`, `list` | `core.asar/renderer.js @ 6302477, 7878032` |
| `/mid_enterprise_v2/api/enterprise/sharedir/quit` | POST | `EntShareDirQuit` | `pan-desktop` | Form `fs_id` | `err_msg`, `errno` | `core.asar/renderer.js @ 8405433, core.asar/9899.js @ 711794` |
| `/mid_enterprise_v2/api/enterprise/sharedir/transadmin` | POST | `EntShareDirTransAdmin` | `pan-desktop` | `to_uk`, Form `paths` | `err_msg`, `errno` | `core.asar/renderer.js @ 8406127, core.asar/1707.js @ 52122` |
| `/mid_enterprise_v2/share/set` | POST | `EntShareSet` | `pan-desktop` | Form `channel_list`, Form `schannel`, Form `path_list`, Form `pwd`, Form `period`, Form `public`, Form `card_type`, Form `ticket`, Form `protect_level`, Form `view_cnt` | `aheadmsg`, `createsharetips_ldlj`, `errno`, `link`, `shorturl`, `show_msg`, `tailmsg` | `core.asar/renderer.js @ 8404230, 8407495, core.asar/2739.js @ 124073` |
| `/mid_enterprise_v2/share/taskquery` | GET | `EntShareTaskQuery` | `pan-desktop` | `taskid`, `app_id`, `cid` | `errno`, `progress`, `status`, `task_errno` | `core.asar/renderer.js @ 6302577, core.asar/3601.js @ 22254, core.asar/1468.js @ 335958` |
| `/mid_enterprise_v2/share/transfer` | POST | `EntShareTransfer` | `pan-desktop` | `shareid`, `from`, `app_id`, `cid`, `tocid`, `bdstoken`, `sekey`, `ondup`, `async`, Form `fsidlist`, Form `path` | `duplicated`, `errno`, `info`, `show_msg`, `target_file_nums`, `task_id` | `core.asar/renderer.js @ 6303048, core.asar/3601.js @ 22488, core.asar/1468.js @ 331826` |
| `/mid_mucw/api/ostp/share/cancel` | POST | `OstpShareCancel` | `pan-desktop` | `web=false`, `bdstoken`, `sharedSpaceId`, Form `shareid_list` | `errmsg`, `errno`, `request_id` | `core.asar/renderer.js @ 6299512, core.asar/9931.js @ 151332` |
| `/mid_mucw/api/ostp/share/sstransfer` | POST | `OstpShareTransfer` | `pan-desktop` | `shareid`, `from`, `sharedSpaceId`, `tosharedSpaceId`, `app_id`, `ondup`, `sekey`, `async`, `force`, Form `fsidlist`, Form `path` | `errno`, `newno`, `show_msg`, `target_file_nums`, `task_id` | `core.asar/renderer.js @ 6299025, core.asar/1468.js @ 276659, 353000` |
| `/mid_mucw/share/record` | GET | `OstpShareRecord` | `pan-desktop` | `web=1`, `is_batch=1`, `sharedSpaceId`, `page`, `num`, `order`, `desc` | `createsharetips_ldlj`, `errno`, `list` | `core.asar/renderer.js @ 6299121, core.asar/9931.js @ 137229, 138431` |
| `/mid_mucw/share/set` | POST | `OstpShareSet` | `pan-desktop` | `sharedSpaceId`, `app_id`, `download_trans_auth_space`, Form `pwd`, Form `schannel`, Form `period`, Form `path_list`, Form `channel_list`, Form `public`, Form `memo`, Form `view_cnt`, Form `eflag_disable`, Form `shorturl`, Form `is_shared_space`, Form `allow_comment_for_space`, Form `download_trans_auth_space`, Form `water_mark`, Form `water_mark_text` | `errno`, `link`, `shorturl` | `core.asar/renderer.js @ 6299092, mod568695, core.asar/7345.js @ 68448` |
| `/mid_mucw/share/surlinfoinrecord` | GET | `OstpShareSurlInfoInRecord` | `pan-desktop` | `shareid`, `sign`, `bdstoken`, `sharedSpaceId` | `errno`, `pwd` | `core.asar/renderer.js @ 6299270, core.asar/9931.js` |
| `/mid_mucw/share/taskquery` | GET | `OstpShareTaskQuery` | `pan-desktop` | `taskid`, `app_id`, `sharedSpaceId` | `errno`, `progress`, `status`, `task_errno` | `core.asar/renderer.js @ 6299368, core.asar/1468.js @ 276790, 354549` |
| `/share/batch/streaming` | POST | `ShareBatchStreaming` | `pcs-kernel` | `check_blue=1`, `vip=2`, `esl=1`, `isplayer=1`, `type`, Form `fsids`, Form `shareid`, Form `pwd`, Form `sekey`, Form `uk` | `data`, `errno` | `kernel.dll @ 0x1804ad250, 0x1807e3a80` |
| `/share/batchparse` | POST | `ShareBatchParse` | `pan-desktop` | JSON `items` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e4c6a0, 0x180e4cce0` |
| `/share/cancel` | POST | `ShareCancel` | `pan-desktop` | Form `shareid_list` | `err_msg`, `errno` | `core.asar @ 94675331` |
| `/share/list` | GET | `ShareList` | `pan-desktop` | `shareid`, `uk`, `page`, `num`, `dir`, `sekey` | `errno`, `list`, `title` | `browserengine.dll @ 0x180e34c10, core.asar` |
| `/share/mediainfo` | GET | `ShareMediaInfo` | `pan-desktop` | `app_id=250528`, `uk`, `fid`, `shareid`, `type`, `stream_type`, `timestamp`, `sign`, `bdstoken` | `errno`, `info` | `browserengine.dll @ 0x1805e2a10, 0x180a347a0, 0x180a4ac90` |
| `/share/pset` | POST | `SharePset` | `pan-desktop` | Form `fid_list`, Form `schannel`, Form `channel_list`, Form `pwd`, Form `period`, Form `shorturl` | `errno`, `link`, `shorturl` | `core.asar/main.js @ 69314, core.asar/renderer.js @ 6308228, video_player.asar/main.js @ 94445` |
| `/share/record` | GET | `ShareRecord` | `pan-desktop` | `page`, `num` | `errno`, `list` | `core.asar @ 94674931` |
| `/share/risklabel` | GET | `ShareRiskLabel` | `pan-desktop` | `uk`, `share_id`, `pwd` | `errno`, `hit_risklabel` | `core.asar/main.js @ 77691, core.asar/renderer.js @ 6314664, core.asar/1468.js @ 375918` |
| `/share/pset` | POST | `ShareSet` | `pan-desktop` | Form `fid_list`, Form `schannel`, Form `channel_list`, Form `pwd`, Form `period`, Form `shorturl`, Form `public`, Form `eflag_disable`, Form `view_cnt` | `ctime`, `errno`, `link`, `shareid`, `shorturl` | `core.asar @ 28545055, 78730908` |
| `/share/streaming` | GET | `ShareStreaming` | `pan-desktop` | `app_id=250528`, `ehps=0`, `isplayer=1`, `type`, `uk`, `fid`, `shareid`, `stream_type`, `timestamp`, `sign`, `bdstoken` | `data`, `errno` | `browserengine.dll @ 0x1805e31a0, 0x180a35110, 0x180a4a950` |
| `/share/subscribe` | POST | `ShareSubscribe` | `pan-desktop` | `method`, Form `list`, Form `transfer_path` | `errno`, `error_code` | `browserengine.dll @ 0x180e42c90, 0x180e43e10` |
| `/share/taskquery` | GET | `ShareTaskQuery` | `pan-desktop` | `taskid` | `errno`, `status`, `task_errno` | `core.asar @ 88255877` |
| `/share/transfer` | POST | `ShareTransfer` | `pan-desktop` | `shareid`, `from`, `force`, `ondup`, `async`, `sekey`, Form `fsidlist`, Form `path` | `errno`, `extra`, `taskid` | `browserengine.dll @ 0x180e3a110, 0x180e39b50, core.asar @ 2290614` |
| `/share/transfer/launch` | GET | `ShareTransferLaunch` | `pan-desktop` | — | `data`, `errno` | `core.asar/main.js @ 79097, core.asar/2842.js#m143908` |
| `/share/transfer/switch` | GET | `ShareTransferSwitch` | `pan-desktop` | `share_id`, `share_uk`, `auto_transfer` | `data`, `errno` | `core.asar/main.js @ 77771, core.asar/1468.js @ 369050` |
| `/share/verify` | POST | `ShareVerify` | `pan-desktop` | `surl`, Form `pwd`, Form `vcode`, Form `vcode_str` | `errno`, `randsk` | `browserengine.dll @ 0x180e37bb0, 0x180e37920, core.asar @ 30849828` |
| `/sharedir/cancel` | POST | `ShareDirCancel` | `pan-desktop` | Form `fid / fidlist` | `errno`, `error_code` | `browserengine.dll @ 0x18055c2e0, 0x18055c8c0` |
| `/sharedir/file/dirsize` | GET | `ShareDirFileDirSize` | `pan-desktop` | `owner_uk`, `fsid_list`, `sign` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x181846148` |
| `/sharedir/file/dirsizetask` | GET | `ShareDirFileDirSizeTask` | `pan-desktop` | `owner_uk`, `taskid`, `sign` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1818461c0` |
| `/sharedir/file/list` | GET | `ShareDirFileList` | `pan-desktop` | `folder=0`, `show_empty=1`, `dir`, `start`, `limit`, `order`, `by` | `data`, `errno` | `browserengine.dll @ 0x181846070, 0x180559da0` |
| `/sharedir/list` | GET | `ShareDirList` | `pan-desktop` | `sort_type=1`, `start`, `limit`, `method`, `reverse` | `errno`, `has_more`, `list` | `browserengine.dll @ 0x1805e4000, 0x1805555f0` |
| `/sharedir/member/leave` | POST | `ShareDirMemberLeave` | `pan-desktop` | Form `fid`, Form `uk`, Form `delete_files` | `errno`, `request_id`, `task_id` | `browserengine.dll @ 0x18055d1a0, 0x18055d990` |

## 8. IM, Friends, Groups & Transfer Cards

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/aiknowledgeapi/msg/msgread` | POST | `AiKnowledgeMsgRead` | `pan-desktop` | Form `msg_id` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js@6288705 (mod948879.Oz); core.asar:2842.js@3352617; core.asar:main.js@77338` |
| `/aiknowledgeapi/msg/unreadmsglist` | GET | `AiKnowledgeUnreadMsgList` | `pan-desktop` | — | `data`, `errno` | `core.asar:renderer.js@6288642 (mod948879.rp); core.asar:2842.js@3352454; core.asar:main.js@77276` |
| `/api/getaddfriendqrcode` | GET | `GetAddFriendQrCode` | `pan-bootstrap` | `web=1`, `clienttype=0` | `error_code`, `error_msg`, `request_id` | `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@744; core.asar:renderer.js@2927318, @8252618` |
| `/basembox/batch/streaming` | GET | `BaseMboxBatchStreaming` | `pan-desktop` | `timestamp`, `sign` | `data`, `errno` | `kernel.dll @ 0x1804b87c0` |
| `/basembox/console/ruleadd` | POST | `BaseMboxConsoleRuleAdd` | `pan-desktop` | `entity_type`, `entity_id`, `rule_name`, `key_words`, `content`, `file_list` | `errno`, `show_msg` | `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@499; core.asar:renderer.js@2908455` |
| `/basembox/console/ruledelete` | POST | `BaseMboxConsoleRuleDelete` | `pan-desktop` | `rule_id`, `entity_type`, `entity_id` | `errno`, `show_msg` | `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@817; core.asar:renderer.js@2908587` |
| `/basembox/console/rulelist` | GET | `BaseMboxConsoleRuleList` | `pan-desktop` | `entity_type`, `entity_id` | `data`, `errno`, `show_msg` | `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@341; core.asar:renderer.js@2908390` |
| `/basembox/console/rulemodify` | POST | `BaseMboxConsoleRuleModify` | `pan-desktop` | `rule_id`, `entity_type`, `entity_id`, `rule_name`, `key_words`, `content`, `file_list`, `switch_status` | `errno`, `show_msg` | `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@657; core.asar:renderer.js@2908520` |
| `/basembox/console/ruleswitchmodify` | POST | `BaseMboxConsoleRuleSwitchModify` | `pan-desktop` | `rule_list` | `errno`, `show_msg` | `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@989; core.asar:renderer.js@2908660` |
| `/basembox/console/switchmodify` | POST | `BaseMboxConsoleSwitchModify` | `pan-desktop` | `entity_type`, `entity_id`, `status` | `errno`, `show_msg` | `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@1165; core.asar:renderer.js@2908738` |
| `/basembox/follow/getinfo` | GET | `BaseMboxFollowGetInfo` | `pan-desktop` | `cid` | `errno`, `is_follow` | `core.asar:renderer.js@2913635 (imcEnterpriseInvite.getInfoByFollow)` |
| `/basembox/follow/set` | GET | `BaseMboxFollowSet` | `pan-desktop` | `method`, `source`, `cid` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js@2913528 (imcEnterpriseInvite.pullApi)` |
| `/basembox/group/search` | POST | `BaseMboxGroupSearch` | `pan-desktop` | Form `data` | `errno`, `result`, `tokenList` | `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@811; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@82426; core.asar:renderer.js@2068682` |
| `/imbox/file/recentv2` | GET | `ImboxFileRecentV2` | `pan-desktop` | `app_id=250528`, `web=1`, `session_id`, `id` | `data`, `errno` | `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@1638; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@73578; core.asar:renderer.js@2069091` |
| `/imbox/msg/pull` | GET | `ImboxMsgPullGet` | `pan-desktop` | `pulltype`, `sids`, `needprofile`, `identity`, `showlink`, `new_share_notice`, `cursors` | `errno`, `sessions` | `core.asar:renderer.js@6312845 (mod229601.TE); core.asar:2842.js@3351178` |
| `/imbox/msg/pull` | POST | `ImboxMsgPull` | `pan-desktop` | Form `pulltype`, Form `sids`, Form `needprofile`, Form `identity`, Form `showtransfer` | `errno`, `sessions` | `core.asar:renderer.js@6313794 (mod229601.r4), @7912797; core.asar:main.js@74373 (imbox_pull_msg)` |
| `/imbox/msg/send` | POST | `ImboxMsgSend` | `pan-desktop` | Form `data` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js@6313942 (mod229601.sj); core.asar:6931.js@216830; core.asar:2842.js@3225534` |
| `/imbox/msg/setzero` | POST | `ImboxMsgSetZero` | `pan-desktop` | Form `sid`, Form `timestamp`, Form `lastreadtime` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js@6309825 (mod229601.YG); core.asar:6068.js@339327` |
| `/imbox/multimsg/task` | POST | `ImboxMultiMsgTask` | `pan-desktop` | Form `data` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js@6309767 (mod229601.ax); core.asar:6931.js@216175` |
| `/mbox/batchtransfer/commit` | POST | `MboxBatchTransferCommit` | `pan-desktop` | `app_id=250528`, `web=1`, `bdstoken`, Form `msg_ids`, Form `path`, Form `type`, Form `gid` | `errno`, `task_id` | `app.asar:node_modules/@baidu/disk-im-c/api/transfer.js@1301; app.asar:node_modules/@baidu/disk-im-c/components/common/imTransfer/index.vue@16376; core.asar:renderer.js@2056600` |
| `/mbox/batchtransfer/status` | GET | `MboxBatchTransferStatus` | `pan-desktop` | `app_id=250528`, `web=1`, `task_id`, `type` | `errno`, `process`, `success`, `total` | `app.asar:node_modules/@baidu/disk-im-c/api/transfer.js@1560; app.asar:node_modules/@baidu/disk-im-c/components/common/imTransfer/index.vue@17389; core.asar:renderer.js@2056744` |
| `/mbox/group/deletemsg` | GET | `MboxGroupDeleteMsg` | `pan-desktop` | `bdstoken`, `gid`, `msgid_list`, `type`, `from_uk` | `errmsg`, `errno`, `request_id` | `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@975; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@71168; core.asar:renderer.js@2068756` |
| `/mbox/group/join` | GET | `MboxGroupJoin` | `pan-desktop` | `aid=14839`, `hjs=1`, `ev=add_group`, `app=universe`, `gid`, `invite_uk`, `invite_time`, `sign`, `pre_join`, `source` | `errmsg`, `errno`, `records` | `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@7616; app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/controller.js@3467; core.asar:main.js@279741` |
| `/mbox/group/list` | GET | `MboxGroupList` | `pan-desktop` | `start` | `count`, `errno`, `records` | `core.asar:renderer.js@6309428 (mod229601.oq); core.asar:6931.js@210828; core.asar:main.js@72682 (get_group_list)` |
| `/mbox/group/listshare` | GET | `MboxGroupListShare` | `pan-desktop` | `type`, `gid`, `limit`, `desc`, `last_msg_time` | `errno`, `has_more`, `last_msg_time`, `records` | `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@634; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@35665; core.asar:renderer.js@2068605` |
| `/mbox/group/specialcreate` | POST | `MboxGroupSpecialCreate` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/risk.js@1124; core.asar:renderer.js@2943900` |
| `/mbox/msg/cancelshare` | GET | `MboxMsgCancelShare` | `pan-desktop` | `app_id=250528`, `web=1`, `bdstoken`, `to_uk`, `to_ciduk`, `msg_ids`, `op_type` | `errmsg`, `errno`, `request_id` | `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@1391; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@71087; core.asar:renderer.js@2068962` |
| `/mbox/msg/historysession` | GET | `MboxMsgHistorySession` | `pan-desktop` | — | `errno`, `records` | `core.asar:renderer.js@6309478 (mod229601.Gg); core.asar:6931.js@211146; core.asar:main.js@72727 (get_recent_list)` |
| `/mbox/msg/sessioninfo` | POST | `MboxMsgSessionInfo` | `pan-desktop` | Form `type`, Form `to_uk`, Form `to_ciduk`, Form `cursor` | `errno`, `records` | `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@453; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@38778; core.asar:renderer.js@2068523` |
| `/mbox/msg/shareinfo` | GET | `MboxMsgShareInfo` | `pan-desktop` | `app_id=250528`, `from_uk`, `gid`, `type`, `to_uk`, `fs_id`, `msg_id`, `timestamp`, `sign`, `bdstoken` | `errno`, `info` | `browserengine.dll @ 0x1805d4fe0, 0x180a33630, 0x180a493f0` |
| `/mbox/msg/streaming` | GET | `MboxMsgStreaming` | `pan-desktop` | `app_id=250528`, `ehps=0`, `esl=1`, `stream_type`, `from_uk`, `gid`, `type`, `to_uk`, `fs_id`, `msg_id`, `timestamp`, `sign`, `bdstoken` | `data`, `errno` | `browserengine.dll @ 0x1805ecb50, 0x180a34100, 0x180a49eb0` |
| `/mbox/msg/transfer` | POST | `MboxMsgTransfer` | `pan-desktop` | `app_id=250528`, `web=1`, `bdstoken`, Form `app_id`, Form `path`, Form `from_uk`, Form `from_ciduk`, Form `to_uk`, Form `to_ciduk`, Form `msg_id`, Form `ondup`, Form `async`, Form `fs_ids`, Form `gid`, Form `type` | `errno`, `task_id` | `app.asar:node_modules/@baidu/disk-im-c/api/transfer.js@757; app.asar:node_modules/@baidu/disk-im-c/components/common/imTransfer/index.vue@12672; core.asar:renderer.js@6314416 (mod229601.vE)` |
| `/mbox/relation/addfriend` | GET | `MboxRelationAddFriend` | `pan-desktop` | `uk`, `type`, `scene`, `bdstoken`, `text`, `answer`, `captchatype`, `captchaidentity` | `errmsg`, `errno`, `permission`, `status` | `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@463; app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/controller.js@22289; core.asar:renderer.js@2955407` |
| `/mbox/relation/getfollowlist` | GET | `MboxRelationGetFollowList` | `pan-desktop` | `start`, `limit` | `errno`, `has_more`, `records` | `core.asar:renderer.js@6309428 (mod229601.H8); core.asar:6931.js@210485; core.asar:main.js@72625 (get_friend_list)` |
| `/mbox/relation/newfriendverification/get` | GET | `MboxNewFriendVerificationGet` | `pan-desktop` | `uk` | `data`, `errno` | `core.asar:renderer.js@6310475 (mod229601.l8); core.asar:3334.js@731838; core.asar:main.js@73103 (privacy_get)` |
| `/mbox/relation/newfriendverification/set` | GET | `MboxNewFriendVerificationSet` | `pan-desktop` | `type`, `question`, `setting` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js@6310444 (mod229601.EF); core.asar:3334.js@603284, @604331; core.asar:main.js@73172 (privacy_set)` |
| `/mbox/usergroup/search` | GET | `MboxUserGroupSearch` | `pan-desktop` | `searchtype`, `user_list`, `encrypt`, `aid`, `hjs`, `ev`, `app` | `errmsg`, `errno`, `list` | `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@7616; core.asar:renderer.js@2930542, @2954380; core.asar:main.js@279699` |
| `/mid_enterprise_v2/imbox/msg/pull` | POST | `EnterpriseImboxMsgPull` | `pan-desktop` | `ciduk`, Form `pulltype`, Form `sids`, Form `needprofile`, Form `identity` | `errno`, `sessions` | `core.asar:renderer.js@8405207 (mod926982.Y_); core.asar:6254.js` |
| `/mid_enterprise_v2/mbox/msg/shareinfo` | GET | `EnterpriseMboxMsgShareInfo` | `pan-desktop` | `app_id=24029990`, `from_uk`, `gid`, `type`, `to_uk`, `fs_id`, `msg_id`, `timestamp`, `sign`, `bdstoken` | `errno`, `info` | `browserengine.dll @ 0x1805d4fe0, 0x180a33630` |
| `/mid_enterprise_v2/mbox/msg/streaming` | GET | `EnterpriseMboxMsgStreaming` | `pan-desktop` | `app_id=24029990`, `ehps=0`, `esl=1`, `stream_type`, `from_uk`, `gid`, `type`, `to_uk`, `fs_id`, `msg_id`, `timestamp`, `sign`, `bdstoken` | `data`, `errno` | `browserengine.dll @ 0x1805ecb50, 0x180a34100` |
| `/transfer/card` | GET | `TransferCard` | `pan-desktop` | `limit` | `data`, `errno` | `core.asar:renderer.js@6309528 (mod229601.Yh); core.asar:2842.js@2963622; core.asar:main.js@72780 (get_transfer_card)` |

## 9. Offline Download (Cloud DL)

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/rest/2.0/services/cloud_dl` | GET | `CloudDlListTask` | `pan-desktop` | `method=list_task`, `start`, `limit`, `need_task_info`, `status` | `request_id`, `task_info`, `total` | `core.asar @ 78734905` |
| `/rest/2.0/services/cloud_dl` | GET | `CloudDlQueryTask` | `pan-desktop` | `method=query_task`, `task_ids`, `op_type` | `request_id`, `task_info` | `core.asar @ 78734905` |
| `/rest/2.0/services/cloud_dl` | POST | `CloudDlAddTask` | `pan-desktop` | `method=add_task`, Form `source_url`, Form `save_path`, Form `selected_idx`, Form `file_sha1` | `rapid_download`, `request_id`, `task_id` | `core.asar @ 78734905` |
| `/rest/2.0/services/cloud_dl` | POST | `CloudDlGprogress` | `pan-desktop` | `method=gprogress`, `app_id`, `btih`, Form `select_idx` | `data`, `errno` | `browserengine.dll @ 0x180e65470, 0x180e655d0, 0x180e65de0` |
| `/rest/2.0/services/cloud_dl` | POST | `CloudDlManageTask` | `pan-desktop` | `method`, Form `task_id` | `error_code`, `request_id` | `core.asar @ 78734905` |

## 10. Video, Audio, Streaming & Subtitles

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/batch/streaming` | GET | `BatchStreaming` | `pan-desktop` | `timestamp`, `sign` | `data`, `errno` | `kernel.dll @ 0x1804b87c0` |
| `/api/mediainfo` | GET | `MediaInfo` | `pan-desktop` | `ehps=0`, `app_id`, `type`, `path` | `errno`, `info` | `browserengine.dll @ 0x181844190` |
| `/api/resource/subtitle` | POST | `GetResourceSubtitle` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 229601 fFn / H9)` |
| `/api/streaming` | POST | `Streaming` | `pan-desktop` | `ehps=0`, `isplayer=1`, `check_blue=1`, `app_id`, `type`, `adToken`, Form `path` | `adToken`, `errno` | `browserengine.dll @ 0x180acbd70, 0x180acd000` |
| `/api/videobe/skip/add` | GET | `VideoBeSkipAdd` | `pan-desktop` | `path` | `data`, `errno` | `core.asar:renderer.js (mod 229601 go9 / zr), core.asar:9231.js` |
| `/api/videobe/skip/get` | GET | `VideoBeSkipGet` | `pan-desktop` | `path` | `data`, `errno` | `core.asar:renderer.js (mod 229601 Pbb / E9), core.asar:9231.js` |
| `/api/videomark/add` | POST | `VideoMarkAdd` | `pan-desktop` | Form `fsid`, Form `marktime`, Form `desc`, Form `img_id` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 854780 c6 / ecn, mod 229369, mod 448146)` |
| `/api/videomark/del` | POST | `VideoMarkDel` | `pan-desktop` | Form `fsid`, Form `marktime` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 854780 m / apW, mod 229369)` |
| `/api/videomark/download` | GET | `VideoMarkDownload` | `pan-desktop` | `type=fs`, `path` | `data`, `errno`, `show_msg` | `core.asar:renderer.js (mod 854780 HF / VqS), core.asar:8642.js, core.asar:9231.js` |
| `/api/videomark/imageTrans` | POST | `VideoMarkImageTrans` | `pan-desktop` | Form `image` | `data`, `errno`, `show_msg` | `core.asar:renderer.js (mod 854780 yV / dNz), core.asar:8642.js` |
| `/api/videomark/list` | POST | `VideoMarkList` | `pan-desktop` | Form `fsid`, Form `cursor` | `cursor`, `errno`, `has_more`, `list`, `show_msg` | `core.asar:renderer.js (mod 854780 PK / Bo3, mod 229369)` |
| `/api/videomark/modify` | POST | `VideoMarkModify` | `pan-desktop` | Form `fsid`, Form `marktime`, Form `desc` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 854780 RZ / pbN, mod 229369, mod 448146)` |
| `/api/videomark/note` | GET | `VideoMarkNote` | `pan-desktop` | `method=query`, `need_tab=1`, `vfsid` | `Info`, `errno` | `core.asar:renderer.js (xV$), video_player.asar:renderer.js (xV$)` |
| `/mid_enterprise_v2/api/mediainfo` | GET | `EnterpriseMediaInfo` | `pan-desktop` | `app_id=24029990`, `ehps=0`, `type`, `path`, `cid` | `errno`, `info` | `browserengine.dll @ 0x181844110` |
| `/mid_enterprise_v2/api/streaming` | GET | `EnterpriseStreaming` | `pan-desktop` | `app_id=24029990`, `ehps=0`, `type`, `path`, `cid` | `adToken`, `errno` | `browserengine.dll @ 0x1805ecb50, 0x1818442b0` |
| `/mid_mucw/api/ostp/file/streaming` | POST | `OstpStreaming` | `pan-desktop` | `ehps=0`, `isplayer=1`, `check_blue=1`, `app_id`, `type`, `sharedSpaceId`, `adToken`, Form `path` | `adToken`, `errno` | `browserengine.dll @ 0x180acbd70, 0x180acd000` |
| `/recommend/video/list` | GET | `RecommendVideoList` | `pan-desktop` | `fsid`, `share_uk`, `play_source` | `data`, `errno` | `core.asar:renderer.js (mod 229601 SlM / Hy), core.asar:8642.js` |
| `/search/status/subtitle` | POST | `SubtitleIndexStatus` | `pan-desktop` | `scene`, `appid`, `user_type`, `uid`, JSON `file_fsids` | `data`, `errno` | `core.asar:renderer.js (mod 926982 YV), core.asar:1857.js/3393.js/5239.js (mod 22005 XC)` |
| `/search/subtitle/list` | GET | `SearchSubtitleList` | `pan-desktop` | `fsid`, `md5`, `query`, `from` | `data`, `errno` | `core.asar:renderer.js (mod 229601 r3G / h$), core.asar:8642.js` |
| `/star/batch/streaming` | GET | `StarBatchStreaming` | `pan-desktop` | `type`, `dk`, `uk`, `fs_ids` | `data`, `errno` | `kernel.dll @ sub_1804AD250 (star branch)` |
| `/videowall/info/resourcefilelist` | POST | `VideoWallResourceFileList` | `pan-desktop` | `resourceid`, `limit`, `page`, `fromscene`, `ignorefile`, `sign`, `timestamp` | `data`, `errno` | `core.asar:renderer.js (mod 811713 Hz / _Qg), video_player.asar:renderer.js (mod 27183 te / _Qg)` |
| `/videowall/list/allkind` | POST | `VideoWallListAllKind` | `pan-desktop` | `fromscene` | `data`, `errno` | `core.asar:renderer.js (mod 811713 im / $w9), core.asar:1441.js` |
| `/videowall/list/collection` | POST | `VideoWallListCollection` | `pan-desktop` | `page`, `limit` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1805ee390, 0x180ed3d10` |
| `/videowall/list/importfile` | POST | `VideoWallListImportFile` | `pan-desktop` | `limit`, `page` | `data`, `errno`, `show_msg` | `video_player.asar:renderer.js (mod 67750 eC / Rqu)` |
| `/videowall/list/mainpage` | POST | `VideoWallListMainPage` | `pan-desktop` | `fromscene` | `data`, `errno` | `core.asar:renderer.js (mod 811713 TZ / e4m), video_player.asar:renderer.js (e4m)` |
| `/videowall/list/resourceSearch` | POST | `VideoWallResourceSearch` | `pan-desktop` | `fromscene`, Form `key`, Form `limit`, Form `page`, Form `sign`, Form `timestamp` | `data`, `errno` | `core.asar:1441.js (w6U), video_player.asar:mediaHome.js (w6U)` |
| `/videowall/list/scraped` | POST | `VideoWallListScraped` | `pan-desktop` | `page`, `limit`, `sourcetype`, `order`, `desc`, `fromscene`, `mtype` | `data`, `errno` | `core.asar:renderer.js (mod 811713 Tp / wLQ), video_player.asar:renderer.js (wLQ)` |
| `/videowall/list/search` | POST | `VideoWallListSearch` | `pan-desktop` | `limit`, `page`, `fromscene`, `key`, Form `searchfield`, Form `orderby` | `data`, `errno` | `core.asar:renderer.js (mod 811713 m8 / d0h), video_player.asar:renderer.js (mod 27183 m8 / d0h)` |
| `/videowall/list/tag` | POST | `VideoWallListTag` | `pan-desktop` | `limit`, `page` | `data`, `errno` | `video_player.asar:renderer.js (mod 27183 oM / g4O)` |
| `/videowall/list/tagfile` | POST | `VideoWallListTagFile` | `pan-desktop` | `limit`, `page`, `fromscene`, Form `tagid` | `data`, `errno` | `core.asar:renderer.js (mod 811713 d$ / aAy), video_player.asar:renderer.js (mod 27183 oH / aAy)` |
| `/videowall/list/videofile` | POST | `VideoWallListVideoFile` | `pan-desktop` | `limit`, `page`, `path` | `data`, `errno`, `show_msg` | `video_player.asar:renderer.js (mod 67750 W4 / Vbk)` |
| `/videowall/manage/asyncunscraped` | POST | `VideoWallManageAsyncUnscraped` | `pan-desktop` | `type`, `task_id`, Form `fidlist`, Form `resourcelist` | `data`, `errno`, `show_msg` | `video_player.asar:renderer.js (mod 67750 zs / t8 / Ij2)` |
| `/videowall/manage/checkauth` | POST | `VideoWallManageCheckAuth` | `pan-desktop` | `fromscene` | `data`, `errno` | `core.asar:renderer.js (mod 811713 Ml / jkg)` |
| `/videowall/manage/collectadd` | POST | `VideoWallCollectAdd` | `pan-desktop` | `type=2`, `source_type`, Form `resource_list` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180ed1240, 0x180ed1b00` |
| `/videowall/manage/collectdel` | POST | `VideoWallCollectDel` | `pan-desktop` | `type=2`, `source_type`, `delall`, Form `resource_list` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180ed2700, 0x180ed2fd0` |
| `/videowall/manage/edit` | POST | `VideoWallManageEdit` | `pan-desktop` | Form `fsid`, Form `origin_resource_id`, Form `target_resource_id` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180ed4af0, 0x180ed4ec0` |
| `/videowall/manage/grantauth` | POST | `VideoWallManageGrantAuth` | `pan-desktop` | `fromscene` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 811713 Od / nx)` |
| `/videowall/manage/move` | POST | `VideoWallManageMove` | `pan-desktop` | `resource_id`, Form `pathlist` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180ed5c40, 0x180ed6030` |
| `/videowall/manage/queryunscraped` | POST | `VideoWallManageQueryUnscraped` | `pan-desktop` | `task_id` | `data`, `errno`, `show_msg` | `video_player.asar:renderer.js (mod 67750 cK / iTW)` |
| `/videowall/manage/refresh` | POST | `VideoWallManageRefresh` | `pan-desktop` | Form `pathlist` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180ed5c40, 0x180ed6030` |
| `/videowall/manage/refreshprogress` | POST | `VideoWallManageRefreshProgress` | `pan-desktop` | Form `pathlist` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180ed5c40, 0x180ed6030` |
| `/videowall/manage/start` | POST | `VideoWallManageStart` | `pan-desktop` | `type=2`, `source_type`, `timestamp`, `sign`, Form `fileinfolist` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180ecf600, 0x180ecf9c0, 0x180ed0360` |

## 11. AI Features (Photo, Search, OCR, Notes, Translation, Docs)

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/aiknowledgeapi/quota/query` | GET | `AiKnowledgeQuotaQuery` | `pan-desktop` | — | `data`, `errno` | `core.asar:renderer.js#m948879 (p3), core.asar:2842.js` |
| `/aiknowledgeapi/record/analysisretry` | POST | `AiKnowledgeAnalysisRetry` | `pan-desktop` | Form `kid`, Form `fsid` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js#m948879 (rk), core.asar:6068.js` |
| `/aipic/image/filemetas` | GET | `AiPicImageFileMetas` | `pan-desktop` | `fids`, `cid` | `errno`, `list` | `core.asar:1199.js#m408160 (Rb), core.asar:6217.js, core.asar:8219.js, BaiduNetdiskImageViewer.exe @ 0x140060200` |
| `/aipic/image/gettagsv2` | GET | `AiPicImageGetTagsV2` | `pan-desktop` | `key=tag`, `type`, `start`, `limit` | `data`, `errno` | `core.asar:renderer.js#m229601 (Pb), core.asar:1441.js` |
| `/aipic/manage/user/info` | POST | `AiPicManageUserInfo` | `pan-desktop` | — | `data`, `errno` | `core.asar:3334.js#m779668 (l), core.asar:6134.js, BaiduNetdiskImageViewer.exe @ 0x14001a4a0` |
| `/aipic/online/screenclear/createtask` | POST | `ScreenClearCreateTask` | `pan-desktop` | — | `errno`, `taskid` | `browserengine.dll @ 0x180d5dba0, 0x180d5dd50` |
| `/aipic/online/screenclear/delete` | POST | `ScreenClearDelete` | `pan-desktop` | JSON `fsids` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180d64a40, 0x180d654f0` |
| `/aipic/online/screenclear/gettask` | POST | `ScreenClearGetTask` | `pan-desktop` | — | `errno`, `error_msg`, `fail_msg`, `file_num`, `file_size`, `schedule`, `status` | `browserengine.dll @ 0x180d5e720, 0x180d5e8d0` |
| `/aipic/online/screenclear/listfile` | POST | `ScreenClearListFile` | `pan-desktop` | Form `cursor` | `cursor`, `errno`, `list` | `browserengine.dll @ 0x180d62920, 0x180d63d80` |
| `/aisearch/agent/memorycenter/getmemorycenteruserinfo` | GET | `AiSearchMemoryCenterUserInfo` | `pan-desktop` | — | `errno`, `proactive_service_switch`, `switch` | `core.asar:2842.js (Nr.Ovv)` |
| `/aisearch/agent/memorycenter/getrecommendcards` | POST | `AiSearchMemoryCenterRecommendCards` | `pan-desktop` | JSON `from`, JSON `agent_version`, JSON `rn` | `card_list`, `cards`, `data`, `errno`, `list` | `core.asar:2842.js (Nr.eDI)` |
| `/aisearch/agent/memorycenter/reportusercard` | POST | `AiSearchMemoryCenterReportUserCard` | `pan-desktop` | JSON `card_ids`, JSON `from`, JSON `agent_version`, JSON `report_type` | `data`, `errno` | `core.asar:2842.js (Nr.MSw)` |
| `/aisearch/assearch/globalstatus` | POST | `AiSearchGlobalStatus` | `pan-desktop` | Form `app_id` | `errno`, `history_info` | `core.asar:renderer.js#m229601 (iH), core.asar:renderer.js` |
| `/aisearch/assearch/querysug` | POST | `AiSearchQuerySug` | `pan-desktop` | JSON `channel`, JSON `cuid`, JSON `req_num` | `data`, `errno`, `msg` | `core.asar:renderer.js#m229601 (YT), core.asar:renderer.js` |
| `/aisearch/kukuai/getswitch` | GET | `AiSearchKukuAiGetSwitch` | `pan-desktop` | `switch` | `errno`, `list` | `video_player.asar:renderer.js#m69817 (BEU), video_player.asar:renderer.js#m89501` |
| `/aisearch/kukuai/setswitch` | GET | `AiSearchKukuAiSetSwitch` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `video_player.asar:renderer.js#m69817 (Hh2), video_player.asar:renderer.js#m89501` |
| `/aisearch/recommend/tool` | POST | `AiSearchRecommendTool` | `pan-desktop` | JSON `uk`, JSON `fs_ids`, JSON `source`, JSON `experiment` | `data`, `errno` | `core.asar:renderer.js#m581243 (u.Xjd)` |
| `/aisearch/sidebar/status` | POST | `AiSearchSidebarStatus` | `pan-desktop` | Form `method`, Form `content_type` | `data`, `errno` | `core.asar:renderer.js#m167121 (n2), core.asar:8642.js` |
| `/aisearch/user/get` | GET | `AiSearchUserGet` | `pan-desktop` | — | `data`, `errno` | `browserengine.dll @ 0x180adfdf0` |
| `/aisearch/userinfo/update` | GET | `AiSearchUserInfoUpdate` | `pan-desktop` | `tpl_type`, `status` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js#m167121 (LZ), core.asar:3334.js` |
| `/aitrans/audio/apply` | POST | `AiTransAudioApply` | `pan-desktop` | Form `owner_uk`, Form `fs_id`, Form `md5`, Form `file_name`, Form `page`, Form `is_first`, Form `tolan`, Form `op_type`, Form `app_id` | `data`, `errno` | `core.asar:8936.js (g._Ae)` |
| `/aitrans/feedback/add` | POST | `AiTransFeedbackAdd` | `pan-desktop` | JSON `payload` | `data`, `errno` | `browserengine.dll @ 0x180ae37d0` |
| `/aitrans/ppt/common` | GET | `AiTransPptCommon` | `pan-desktop` | `client_type=2`, `method`, `fsid`, `share_uk` | `data`, `errno` | `core.asar:renderer.js#m960132 (hR)` |
| `/aitrans/ppt/get` | GET | `AiTransPptGet` | `pan-desktop` | `client_type=2`, `fsid`, `share_uk` | `data`, `errno` | `app.asar:node_modules/@baidu/netdisk-video-course/dist/videocourse.js (Ya)` |
| `/api/addocr` | POST | `AddOcr` | `pan-desktop` | — | `data`, `errno` | `browserengine.dll @ 0x1809688b0, 0x180968a60` |
| `/api/ainote/create` | GET | `AiNoteCreate` | `pan-desktop` | `type=5`, `op_type=8`, `app_id=250528`, `owner_uk`, `fsid`, `name` | `data`, `errno` | `core.asar:8936.js (g.L$S)` |
| `/api/ainote/list` | POST | `AiNoteList` | `pan-desktop` | Form `type`, Form `fsid`, Form `page`, Form `num`, Form `desc`, Form `op_type`, Form `note_ids`, Form `app_id` | `data`, `errno` | `core.asar:8936.js (g.lkB)` |
| `/api/img2doc/pdfcreate` | POST | `Img2DocPdfCreate` | `pan-desktop` | `app_id=250528`, `cuid`, JSON `payload` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800f1520, 0x180550d40` |
| `/api/img2doc/pdfquery` | GET | `Img2DocPdfQuery` | `pan-desktop` | `app_id=250528`, `cuid`, `task_id` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800f1900, 0x180551050` |
| `/api/img2doc/pic2json` | POST | `Img2DocPic2Json` | `pan-desktop` | `app_id=250528`, `cuid`, JSON `payload` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800f1ce0, 0x180550500` |
| `/api/img2doc/wordcreate` | POST | `Img2DocWordCreate` | `pan-desktop` | `app_id=250528`, `cuid`, JSON `payload` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800f2fc0, 0x1805507f0` |
| `/api/img2doc/wordquery` | GET | `Img2DocWordQuery` | `pan-desktop` | `app_id=250528`, `cuid`, `task_id` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800f33a0, 0x180550ab0` |
| `/api/intelligent/aikusearch` | GET | `AiIntelligentAikuSearch` | `pan-desktop` | `query`, `key`, `category`, `path`, `is_all`, `page`, `num` | `data`, `errno` | `core.asar:renderer.js#m173242 (xQ), core.asar:6780.js` |
| `/api/intelligent/categorysearch` | GET | `AiIntelligentCategorySearch` | `pan-desktop` | `query`, `key`, `category`, `path`, `is_all`, `page`, `num` | `errno`, `list` | `core.asar:1857.js#m22005 (y), core.asar:6780.js` |
| `/api/intelligent/imgcontentsearch` | GET | `AiIntelligentImgContentSearch` | `pan-desktop` | `query`, `key`, `category`, `path`, `is_all`, `page`, `num` | `errno`, `list` | `core.asar:1857.js#m22005 (d), core.asar:6780.js` |
| `/api/intelligent/ocrsearch` | GET | `AiIntelligentOcrSearch` | `pan-desktop` | `query`, `key`, `category`, `path`, `is_all`, `page`, `num` | `errno`, `list` | `core.asar:1857.js#m22005 (h), core.asar:6780.js` |
| `/api/statusocr` | POST | `StatusOcr` | `pan-desktop` | — | `data`, `errno` | `browserengine.dll @ 0x1809688b0, 0x180968a60` |
| `/api/study/easylearn/sniff` | POST | `AiStudyEasyLearnSniff` | `pan-desktop` | JSON `path`, JSON `scene` | `data`, `errno` | `core.asar:2842.js` |
| `/api/study/moments/generate` | POST | `AiStudyMomentsGenerate` | `pan-desktop` | JSON `fsid`, JSON `scene`, JSON `owner_uk` | `data`, `errno` | `core.asar:renderer.js#m56541 (bY), core.asar:renderer.js#m702616` |
| `/api/study/moments/info` | GET | `AiStudyMomentsInfo` | `pan-desktop` | `source`, `fsid`, `owner_uk` | `data`, `errno` | `core.asar:renderer.js#m56541 (KA), core.asar:renderer.js#m702616` |
| `/api/study/moments/setting` | POST | `AiStudyMomentsSetting` | `pan-desktop` | JSON `auto_enable` | `data`, `errno` | `core.asar:renderer.js#m56541 (Ub)` |
| `/api/study/moments/usercfg` | GET | `AiStudyMomentsUserCfg` | `pan-desktop` | `fsid` | `data`, `errno` | `core.asar:renderer.js#m56541 (D6), core.asar:renderer.js#m702616` |
| `/learn/query/roiinfo` | POST | `AiLearnQueryRoiInfo` | `pan-desktop` | `from=4`, `owner_uk`, `fs_ids` | `data`, `errno` | `core.asar:renderer.js#m960132 (zc)` |
| `/learn/query/strategy` | POST | `AiLearnQueryStrategy` | `pan-desktop` | `resource_type=0`, `from=pause`, `query_type=0`, `op_uk`, JSON `resource_info` | `data`, `errno` | `core.asar:renderer.js#m960132, video_player.asar:renderer.js#m89501` |
| `/mid_enterprise_v2/aipic/image/filemetas` | GET | `EnterpriseAiPicFileMetas` | `pan-desktop` | `app_id=24029990`, `cid`, `fids` | `errno` | `EntBaiduNetdiskImageViewer.exe` |
| `/mid_enterprise_v2/api/intelligent/searchbyimg` | GET | `EnterpriseSearchByImg` | `pan-desktop` | `cid`, `fs_ids`, `limit`, `path`, `is_all`, `start_time`, `end_time`, `tag_ids` | `errno`, `list` | `core.asar:1857.js (T.o2), core.asar:renderer.js#m926982` |
| `/mid_enterprise_v2/api/intelligent/videosearch` | POST | `EnterpriseVideoSearch` | `pan-desktop` | `app_id=24029990`, `category`, `query`, `fs_id`, `key`, `path`, `is_all`, `page`, `num` | `data`, `errno`, `list` | `core.asar:1857.js#m22005 (u), core.asar:5239.js, core.asar:6780.js` |
| `/queryintent/queryunderstand` | GET | `QueryUnderstand` | `pan-desktop` | `query` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180dafc80` |
| `/richsearch/autosubtitle/common` | GET | `RichSearchAutoSubtitleCommon` | `pan-desktop` | `client_type=2`, `method`, `fsid`, `share_uk`, `from` | `errno`, `res` | `core.asar:5997.js (j.$4B), core.asar:renderer.js#m960132` |
| `/richsearch/fulltext/get` | GET | `RichSearchFullTextGet` | `pan-desktop` | `query`, `filetype` | `data`, `errno`, `has_more` | `browserengine.dll @ 0x181844d78, 0x1804acfa0` |
| `/richsearch/fulltext/userinfo` | GET | `RichSearchFullTextUserInfo` | `pan-desktop` | `operator`, `source` | `apply_msg`, `errno`, `state_msg` | `core.asar:renderer.js#m229601 (b_), core.asar:9734.js` |
| `/richsearch/recquery/get` | GET | `RichSearchRecQueryGet` | `pan-desktop` | `diffmeta=0`, `diffcontent=0`, `diffimage=0`, `from=search_res`, `app_id=250528`, `query` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x181845410, 0x180db0ab0` |
| `/searchintent/aiqueryintent` | GET | `AiQueryIntent` | `pan-desktop` | `user_type=1`, `sug_type=1`, `intent_version=1`, `query` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180daee50` |
| `/transapi/autosubtitle/correct` | GET | `AiTransAutoSubtitleCorrect` | `pan-desktop` | `owner_uk`, `fsid`, `md5`, `language_original`, `language_expect` | `data`, `errno` | `core.asar:5997.js (j.MgW)` |
| `/yike/aihub/aigc/create` | POST | `AigcCreate` | `pan-desktop` | `app_id=250528`, `cuid`, JSON `payload` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800eed90, 0x18054bd50` |
| `/yike/aihub/aigc/detail` | GET | `AigcDetail` | `pan-desktop` | `app_id=250528`, `cuid`, `record_id` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800ef170, 0x18054c140` |
| `/yike/aihub/aipic/imgbosconf` | GET | `AipicImgBosConf` | `pan-desktop` | `app_id=250528`, `method_id=1`, `cuid`, `time` | `data`, `errno`, `server_time` | `image_edit_sdk.dll @ 0x1800eff70, 0x1801047d0, 0x18054f2e0` |
| `/yike/aihub/aipic/imgcutout` | POST | `AipicImgCutout` | `pan-desktop` | `app_id=250528`, JSON `payload` | `data`, `errno` | `image_edit_sdk.dll @ 0x1800f09b0, 0x18054e3d0` |

## 12. Knowledge Base & Wiki

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/klgbase/path_wiki/wiki/as/open/check` | GET | `WikiOpenCheck` | `pan-desktop` | `cid`, `front_traceId` | `result`, `returnCode` | `core.asar/renderer.js @ 8408758 (mod 926982.pc), 8395966 (mod 775034.FI); core.asar/9899.js @ 965647` |
| `/klgbase/path_wiki/wiki/ku/docs/create` | POST | `WikiDocsCreate` | `pan-desktop` | `cid`, `front_traceId`, JSON `position`, JSON `parentGuid`, JSON `name`, JSON `spaceGuid`, JSON `bookType`, JSON `groupGuid`, JSON `repositoryGuid` | `result`, `returnCode` | `core.asar/renderer.js @ 8408554 (mod 926982.oi), 8396453 (mod 775034.C2); core.asar/9899.js @ 966466` |
| `/klgbase/path_wiki/wiki/ku/docs/dir` | GET | `WikiDocsDir` | `pan-desktop` | `cid`, `front_traceId`, `parentGuid`, `repositoryGuid` | `result`, `returnCode` | `core.asar/renderer.js @ 8407158 (mod 926982.L3), 8396190 (mod 775034.H); core.asar/9899.js @ 966054` |
| `/klgbase/path_wiki/wiki/ku/homepage/follow` | GET | `WikiHomepageFollow` | `pan-desktop` | `pageNum`, `pageSize`, `cid` | `result`, `returnCode` | `core.asar/renderer.js @ 8408278 (mod 926982.i7); core.asar/6254.js @ 367428` |
| `/klgbase/path_wiki/wiki/ku/homepage/records` | GET | `WikiHomepageRecords` | `pan-desktop` | `cid`, `front_traceId`, `pageSize`, `pageNum` | `result`, `returnCode` | `core.asar/renderer.js @ 8407625 (mod 926982.Xq), 8396333 (mod 775034.tX); core.asar/9899.js @ 966272` |
| `/klgbase/path_wiki/wiki/ku/index/info/query` | POST | `WikiIndexInfoQuery` | `pan-desktop` | `cid`, `front_traceId`, JSON `groupGuid`, JSON `repositoryGuid`, JSON `spaceGuid`, JSON `type` | `result`, `returnCode` | `core.asar/renderer.js @ 8407572 (mod 926982.T3), 8396044 (mod 775034.DB); core.asar/9899.js @ 965844` |
| `/knowledge/checkdir` | GET | `KnowledgeCheckDir` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1804ae2e0` |
| `/knowledge/create` | POST | `KnowledgeCreate` | `pan-desktop` | JSON `fsid` | `errmsg`, `errno` | `core.asar/renderer.js @ 6334929 (mod 685027.pA8), 6288880 (mod 948879.zH), 8215260; core.asar/main.js @ 77500; video_player.asar/main.js @ 101308; video_player.asar/renderer.js @ 1579950` |
| `/knowledge/ownlist` | GET | `KnowledgeOwnList` | `pan-desktop` | `page`, `size` | `data`, `errno` | `core.asar/renderer.js @ 6334975 (mod 685027.ycb), 6289188 (mod 948879.z4); core.asar/main.js @ 77546; core.asar/2842.js @ 3083318, 3083614` |
| `/knowledge/sub/act` | POST | `KnowledgeSubAct` | `pan-desktop` | Form `surl`, Form `share_uk`, Form `op` | `errno` | `browserengine.dll @ 0x180e4a8b0, 0x180e4b420` |
| `/knowledge/sub/exist` | GET | `KnowledgeSubExist` | `pan-desktop` | `query_type`, `share_uk`, `surl` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e49f80` |
| `/knowledge/sublist` | GET | `KnowledgeSubList` | `pan-desktop` | `size`, `cursor` | `data`, `errno` | `browserengine.dll @ 0x18054e830` |
| `/knowledge/subnotice` | GET | `KnowledgeSubNotice` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e4beb0` |
| `/mid_enterprise_v2/api/knowledge/doclist` | GET | `KnowledgeDocList` | `pan-desktop` | `app_id=24029990`, `cid`, `repo_id`, `page_id` | `data`, `errno` | `core.asar/renderer.js @ 8406235 (mod 926982.Mo), 8404693 (mod 173242.h); core.asar/9899.js @ 1011710` |
| `/mid_enterprise_v2/api/knowledge/import` | POST | `KnowledgeImport` | `pan-desktop` | `app_id=24029990`, `cid`, `fs_id`, Form `to_space_id`, Form `to_group_id`, Form `to_repo_id`, Form `to_page_id` | `data`, `errno` | `core.asar/renderer.js @ 8406280 (mod 926982.wi), 8404380 (mod 173242.hB); core.asar/9899.js @ 1012547` |
| `/mid_enterprise_v2/api/knowledge/repositories` | GET | `KnowledgeRepositories` | `pan-desktop` | `app_id=24029990`, `cid`, `page`, `pageSize`, `q` | `data`, `errno` | `core.asar/renderer.js @ 8406185 (mod 926982.s2), 8404627 (mod 173242.Bd), 7849312` |

## 13. Enterprise Netdisk (`mid_enterprise_v2` / `entmain` / ACP)

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/apaas/1.0/file/create` | POST | `ApaasFileCreate` | `pan-desktop` | `isdir=0`, Form `path`, Form `size`, Form `uploadid`, Form `target_path`, Form `block_list`, Form `local_ctime`, Form `local_mtime` | `category`, `ctime`, `cur_revision`, `errmsg`, `errno`, `fs_id`, `isdir`, `mtime`, `name`, `path`, `status` | `app.asar:node_modules/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js @ 82000, 77621` |
| `/apaas/1.0/file/precreate` | POST | `ApaasFilePrecreate` | `pan-desktop` | Form `path`, Form `autoinit`, Form `target_path`, Form `block_list`, Form `uploadid`, Form `local_ctime`, Form `local_mtime` | `block_list`, `errno`, `return_type`, `uploadid` | `app.asar:node_modules/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js @ 81841, 77295` |
| `/api/enterprise/bizorg/listallchildren` | POST | `BizOrgListAllChildren` | `pan-desktop` | Form `cid`, Form `dimeNodeId`, Form `nodeTypeId` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 917491, A.JJ @ 7877500)` |
| `/api/enterprise/bizorg/listbymultipath` | POST | `BizOrgListByMultiPath` | `pan-desktop` | `cid`, Form `cid`, Form `pathlist`, Form `nodeTypeId`, Form `dimeNodeId` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 41285.QU), 9899.js @ 1020568` |
| `/api/enterprise/bizorg/listbypath` | GET | `BizOrgListByPath` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:main.js @ 71866, renderer.js @ 6329295; video_player.asar:main.js @ 96832` |
| `/api/enterprise/organization/allorganizationinfo` | GET | `EnterpriseOrgAllInfo` | `pan-desktop` | `type` | `data`, `errmsg`, `errno` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1534241` |
| `/api/enterprise/organization/isorgpotentialuser` | GET | `IsOrgPotentialUser` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180adfdf0` |
| `/api/enterprise/organization/isoverseasuser` | GET | `EnterpriseIsOverseasUser` | `pan-desktop` | — | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.JL, 364042.EE; caller @ 8033708)` |
| `/api/enterprise/organization/prasefollowcode` | GET | `EnterpriseParseFollowCode` | `pan-desktop` | `code` | `data`, `errmsg`, `errno` | `app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 2914553, 2915634` |
| `/api/enterprise/userConfig/getSlider` | GET | `EnterpriseGetSlider` | `pan-desktop` | `app_id=24029990`, `cid`, `type` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 679765.Y @ 6301696, 775034.Y @ 8395731)` |
| `/api/enterprise/userConfig/setSlider` | POST | `EnterpriseSetSlider` | `pan-desktop` | `app_id=24029990`, `cid`, Form `utilsdata`, Form `type` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 679765.Or @ 6301593, 775034.Or @ 8395830)` |
| `/entMain/quota/get` | GET | `EntQuotaGet` | `pan-desktop` | `cid` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.On, 775034.uG @ 8395900; caller @ 7878425)` |
| `/enterprise/acp/entfilepermit/queryCustomizedPermit` | GET | `EnterpriseQueryCustomizedPermit` | `pan-desktop` | `product_id=10000`, `cid` | `data`, `errno` | `browserengine.dll @ 0x181844b40, 0x1805b0de0` |
| `/enterprise/acp/entrole/permit/get` | POST | `AcpEntRolePermitGet` | `pan-desktop` | `cid`, `product_id`, Form `en_names` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 41285.GN @ 8411500; callers @ 7869500, 7874200)` |
| `/enterprise/acp/filepermit/conflictinfo` | GET | `EnterprisePermitConflictInfo` | `pan-desktop` | `cid` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x181846440, 0x18096b090` |
| `/enterprise/consult/addconsult` | POST | `EnterpriseConsultAdd` | `pan-desktop` | `product_type=1`, `cid`, `consult_type`, `verifyCode`, `snsid`, `busno`, JSON `phone`, JSON `consult_type`, JSON `consult_from`, JSON `phone_from`, JSON `name`, JSON `company_name`, JSON `wechat`, JSON `step_no`, JSON `consult_id`, JSON `scale`, JSON `class` | `errmsg`, `errno`, `request_id` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1530190, 1531826, 1532611; core.asar:9899.js @ 826696, 1222915` |
| `/enterprise/consult/getUserPhone` | GET | `EnterpriseConsultGetUserPhone` | `pan-desktop` | — | `data`, `errmsg`, `errno` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1533855` |
| `/enterprise/consult/getconsultrecord` | GET | `EnterpriseConsultGetRecord` | `pan-desktop` | `consult_type` | `data`, `errmsg`, `errno` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1533520` |
| `/entmain/bim/msg/get` | GET | `EntBimMsgGet` | `pan-desktop` | `cid` | `data`, `errmsg`, `errno` | `core.asar:3334.js @ 662189 (mod 926982.p3)` |
| `/entmain/bim/msg/hasnew` | GET | `EntBimMsgHasNew` | `pan-desktop` | `cipher`, `cid` | `data`, `errmsg`, `errno` | `core.asar:renderer.js @ 7871896 (mod 917491.qm)` |
| `/entmain/bim/msg/list` | GET | `EntBimMsgList` | `pan-desktop` | `num`, `cipher`, `cid`, `down` | `data`, `errmsg`, `errno` | `core.asar:renderer.js @ 7870440, 7872250 (mod 917491.T)` |
| `/entmain/bim/msg/read` | POST | `EntBimMsgRead` | `pan-desktop` | Form `all_read`, Form `cipher`, Form `cid` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 7872487 (mod 917491.pl)` |
| `/entmain/bim/msg/set` | POST | `EntBimMsgSet` | `pan-desktop` | `cid`, Form `send_list` | `errmsg`, `errno`, `request_id` | `core.asar:3334.js @ 661847 (mod 926982.Xw)` |
| `/entmain/collect/batchaddcollect` | POST | `EntCollectBatchAdd` | `pan-desktop` | `cid`, Form `fsid_list` | `data`, `errmsg`, `errno` | `core.asar:renderer.js @ 7840257 (mod 917491.e5)` |
| `/entmain/collect/batchdelcollect` | POST | `EntCollectBatchDel` | `pan-desktop` | `cid`, Form `fsid_list` | `data`, `errmsg`, `errno` | `core.asar:renderer.js @ 7840257 (mod 917491.Mf)` |
| `/entmain/entconf/smallflow` | GET | `EntConfSmallFlow` | `pan-desktop` | `type`, `cid` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.Cq, 364042.W2 @ 8401808; caller @ 7826842)` |
| `/entmain/operation/batchAddOperation` | POST | `EntOperationBatchAdd` | `pan-desktop` | `cid`, Form `resource_id_list`, Form `action_type` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 112292 @ 7842181, mod 917491.BK)` |
| `/entmain/operation/batchDelOperation` | POST | `EntOperationBatchDel` | `pan-desktop` | `cid`, Form `resource_id_list`, Form `action_type` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 112292 @ 7842181, mod 917491.vU); 1930.js @ 75183` |
| `/entmain/quota/space` | GET | `EntQuotaSpace` | `pan-desktop` | `app_id=24029990`, `cid` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 926982.Sn, 775034.oL @ 8395580)` |
| `/entmain/watermark/getConf` | GET | `EntWatermarkGetConf` | `pan-desktop` | `app_id=24029990`, `cid`, `scene_types`, `protect_scene_types` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 364042.eF/tR @ 8403185); app.asar:node_modules/@baidu/wp-enterprise-utils/dist/index.js @ 7593; EntBaiduNetdiskImageViewer.exe @ 0x1400b7a48 (string only)` |
| `/entmain/watermark/getShareWatermark` | GET | `EntWatermarkGetShareWatermark` | `pan-desktop` | `app_id`, `share_id`, `uk` | `data`, `errmsg`, `errno` | `app.asar:node_modules/@baidu/wp-enterprise-utils/dist/index.js @ 2381, 7593` |
| `/entmain/watermark/report` | POST | `EntWatermarkReport` | `pan-desktop` | `app_id=24029990`, `cid`, `scene_type`, `fsid`, `action_type` | `errmsg`, `errno`, `request_id` | `app.asar:node_modules/@baidu/wp-enterprise-utils/dist/index.js @ 2498, 12007, 14354` |
| `/entmain/watermark/setConf` | POST | `EntWatermarkSetConf` | `pan-desktop` | `app_id=24029990`, `cid` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 471054.jS @ 6300058)` |
| `/iss/saassearch/applystatus` | GET | `IssSaasSearchApplyStatus` | `pan-desktop` | `app_id=250528`, `clienttype` | `errmsg`, `errno`, `request_id` | `core.asar:1857.js @ 3459, 3393.js @ 216448, 5239.js @ 348080 (mod 926982.vj)` |
| `/mid_enterprise_v2/apaas/transcoding/files` | POST | `EnterpriseApaasTranscodingFiles` | `pan-desktop` | `app_id=24029990`, `cid`, JSON `files` | `errmsg`, `errno`, `request_id` | `EntBaiduNetdiskImageViewer.exe @ 0x14000d910` |
| `/mid_enterprise_v2/apaas/transcoding/process` | POST | `EnterpriseApaasTranscodingProcess` | `pan-desktop` | `app_id=24029990`, `cid`, JSON `taskids` | `errmsg`, `errno`, `request_id` | `EntBaiduNetdiskImageViewer.exe @ 0x14000e0d0` |
| `/mid_enterprise_v2/apaas/transcoding/start` | POST | `EnterpriseApaasTranscodingStart` | `pan-desktop` | `app_id=24029990`, `cid`, JSON `service_id`, JSON `conv_type`, JSON `file_list` | `errmsg`, `errno`, `request_id` | `EntBaiduNetdiskImageViewer.exe @ 0x14000d120` |
| `/mid_enterprise_v2/api/basicfilemetas` | POST | `EnterpriseBasicFileMetas` | `pan-desktop` | `app_id=24029990`, `cid`, Form `fsids` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1805b2940, 0x1805b2fd0` |
| `/mid_enterprise_v2/api/batchcreate` | POST | `EnterpriseBatchCreate` | `bnusdk-pan` | Form `param` | `errno`, `file_res`, `uploadid` | `bnusdk.dll @ 0x180289ba0, 0x1801e3640` |
| `/mid_enterprise_v2/api/batchprecreate` | POST | `EnterpriseBatchPrecreate` | `bnusdk-pan` | Form `param` | `errno`, `file_res`, `uploadid` | `bnusdk.dll @ 0x18028a160, 0x1801e55a0` |
| `/mid_enterprise_v2/api/categorylist` | GET | `EnterpriseCategoryList` | `pan-desktop` | `app_id=24029990`, `cid`, `page`, `num`, `category` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `browserengine.dll @ 0x1818431f0, 0x1805b7680` |
| `/mid_enterprise_v2/api/create` | POST | `EnterpriseCreateCommit` | `bnusdk-pan` | `a=commit`, `app_id=24029990`, `cid`, Form `path`, Form `size`, Form `isdir`, Form `block_list`, Form `method`, Form `rtype`, Form `uploadid` | `category`, `ctime`, `cur_revision`, `errmsg`, `errno`, `fs_id`, `isdir`, `mtime`, `name`, `path`, `status` | `browserengine.dll @ 0x1804b4a80, 0x1804b4ed0` |
| `/mid_enterprise_v2/api/enterprise/log/file/addrecord` | POST | `EnterpriseLogFileAddRecord` | `pan-desktop` | `app_id=24029990`, `cid`, Form `path`, Form `op_type`, Form `op_time` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1805bdf80, 0x1809f2860, 0x1809f2a80, 0x1809f2e00` |
| `/mid_enterprise_v2/api/enterprise/log/file/list` | POST | `EnterpriseLogFileList` | `pan-desktop` | Form `num`, Form `page`, Form `service_type`, Form `op_types`, Form `start_time`, Form `end_time` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 112465.kT; caller @ 7840068)` |
| `/mid_enterprise_v2/api/enterprise/log/following/list` | GET | `EnterpriseLogFollowingList` | `pan-desktop` | — | `data`, `errmsg`, `errno` | `core.asar:1930.js @ 12706, 73520` |
| `/mid_enterprise_v2/api/enterprise/log/following/newupdate` | GET | `EnterpriseLogFollowingNewUpdate` | `pan-desktop` | `last_time` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 917491, UB @ 6302528; caller @ 7844095)` |
| `/mid_enterprise_v2/api/enterprise/log/following/onefilerecord` | GET | `EnterpriseLogFollowingOneFileRecord` | `pan-desktop` | `num`, `service_type`, `fsid`, `page`, `op_types`, `start_time`, `end_time` | `data`, `errmsg`, `errno` | `core.asar:1930.js @ 12852, 77740` |
| `/mid_enterprise_v2/api/enterprise/organization` | GET | `EnterpriseOrganization` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180adfdf0` |
| `/mid_enterprise_v2/api/enterprise/organization/allorganizationinfo` | GET | `EnterpriseAllOrganizationInfo` | `pan-desktop` | — | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 606940.d$, 926982.d$, 364042.SO @ 8401470)` |
| `/mid_enterprise_v2/api/enterprise/organization/checkuserknowledge` | GET | `EnterpriseCheckUserKnowledge` | `pan-desktop` | — | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.Mt, 173242.Hm; caller @ 8030982)` |
| `/mid_enterprise_v2/api/enterprise/organization/querynamecardinfo` | GET | `EnterpriseQueryNamecardInfo` | `pan-desktop` | `tkappid=10000` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 606940.mB, 827167.QA @ 8410160); main.js @ 71588` |
| `/mid_enterprise_v2/api/enterprise/permit/listbypath` | GET | `EnterprisePermitListByPath` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:main.js @ 71804, renderer.js @ 6329233; video_player.asar:main.js @ 96750` |
| `/mid_enterprise_v2/api/enterprise/permit/set` | GET | `EnterprisePermitSet` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:main.js @ 71731, renderer.js @ 6329160; video_player.asar:main.js @ 96680` |
| `/mid_enterprise_v2/api/enterprise/permit/setsharedir` | GET | `EnterprisePermitSetShareDir` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:main.js @ 71946, renderer.js @ 6329375; video_player.asar:main.js @ 96912` |
| `/mid_enterprise_v2/api/enterprise/permit/systemdirlist` | GET | `EnterpriseSystemDirList` | `pan-desktop` | `app_id=24029990`, `cid` | `errno`, `list` | `browserengine.dll @ 0x181844ba0, 0x1805b1c30` |
| `/mid_enterprise_v2/api/enterprise/sharedir/getlist` | GET | `EnterpriseShareDirGetList` | `pan-desktop` | `app_id=24029990`, `cid`, `start`, `limit`, `order`, `desc` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `browserengine.dll @ 0x181843360, 0x1805ad3f0` |
| `/mid_enterprise_v2/api/filemanager` | POST | `EnterpriseFileManager` | `pan-desktop` | `app_id=24029990`, `opera`, `cid`, Form `filelist`, Form `filerevisionlist` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1804b7aa0, 0x1805b43a0` |
| `/mid_enterprise_v2/api/filemetas` | GET | `EnterpriseFileMetas` | `pan-desktop` | `app_id=24029990`, `cid`, `fsids` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `EntBaiduNetdiskImageViewer.exe @ 0x140013b80` |
| `/mid_enterprise_v2/api/filesgetbycollect` | GET | `EnterpriseFilesGetByCollect` | `pan-desktop` | `cid`, `page`, `num`, `path`, `order` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `core.asar:renderer.js @ 7841887 (mod 917491.ZP); 6254.js @ 369183` |
| `/mid_enterprise_v2/api/filesgetbytag` | GET | `EnterpriseFilesGetByTag` | `pan-desktop` | `app_id=24029990`, `cid`, `page`, `num`, `tag_id` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `browserengine.dll @ 0x181843250, 0x1805b5c70` |
| `/mid_enterprise_v2/api/getImagelistbytagid` | GET | `EnterpriseGetImageListByTagId` | `pan-desktop` | `page`, `count`, `cursor` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `core.asar:renderer.js (mod 926982.dP, 606350.Fz @ 8399950; caller @ 7834000)` |
| `/mid_enterprise_v2/api/getfilelist` | POST | `EnterpriseGetFileList` | `bnusdk-pan` | Form `param` | `errno`, `file_res`, `uploadid` | `bnusdk.dll @ 0x18028c8c0, 0x1801e4b60` |
| `/mid_enterprise_v2/api/getpartlist` | POST | `EnterpriseGetPartList` | `bnusdk-pan` | `app_id=24029990`, `cid`, Form `path`, Form `part_list`, Form `uploadid`, Form `method` | `errno`, `part_list`, `request_id` | `bnusdk.dll @ 0x18028d9a0, 0x180220940` |
| `/mid_enterprise_v2/api/imagetaglist` | GET | `EnterpriseImageTagList` | `pan-desktop` | `cursor`, `tag_type`, `page`, `count` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `core.asar:renderer.js (mod 926982.xX, 606350.Cw @ 8399620); 5419.js @ 25628; 9058.js @ 24880` |
| `/mid_enterprise_v2/api/list` | GET | `EnterpriseList` | `pan-desktop` | `app_id=24029990`, `cid`, `dir`, `page`, `num`, `product_type` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `browserengine.dll @ 0x181843130, 0x180494ee0` |
| `/mid_enterprise_v2/api/partcommit` | POST | `EnterprisePartCommit` | `bnusdk-pan` | `app_id=24029990`, `cid`, Form `part_info` | `errmsg`, `errno`, `request_id` | `bnusdk.dll @ 0x18028d430, 0x18021fd20` |
| `/mid_enterprise_v2/api/permit/code` | GET | `EnterprisePermitCode` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `core.asar:main.js @ 71657, renderer.js @ 6329086; video_player.asar:main.js @ 96619` |
| `/mid_enterprise_v2/api/precreate` | POST | `EnterprisePrecreate` | `bnusdk-pan` | `app_id=24029990`, `cid`, Form `path`, Form `size`, Form `isdir`, Form `autoinit`, Form `method`, Form `rtype`, Form `block_list`, Form `content-md5`, Form `slice-md5`, Form `local_ctime`, Form `local_mtime` | `block_list`, `errno`, `return_type`, `uploadid` | `bnusdk.dll @ 0x18028dfa0` |
| `/mid_enterprise_v2/api/rapidupload` | POST | `EnterpriseRapidUpload` | `bnusdk-pan` | `app_id=24029990`, `cid`, Form `path`, Form `content-length`, Form `autoinit`, Form `method`, Form `rtype`, Form `content-md5`, Form `slice-md5`, Form `local_ctime`, Form `local_mtime` | `errno`, `info` | `bnusdk.dll @ 0x18028f250` |
| `/mid_enterprise_v2/api/search` | GET | `EnterpriseSearch` | `pan-desktop` | `app_id=24029990`, `cid`, `key`, `page`, `num`, `dir`, `category`, `tag_id` | `errmsg`, `errno`, `filelist`, `has_more`, `info`, `list` | `browserengine.dll @ 0x181844c70, 0x1804a0b40` |
| `/mid_enterprise_v2/api/taskquery` | GET | `EnterpriseTaskQuery` | `pan-desktop` | `app_id=24029990`, `taskid`, `cid` | `errno`, `status`, `task_errno` | `browserengine.dll @ 0x181845bb0, 0x1804ba3b0` |
| `/mid_enterprise_v2/api/watermark/add` | POST | `EnterpriseWatermarkAdd` | `pan-desktop` | Form `param` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.zP, 364042.Qm @ 8401380); 2739.js @ 119418` |
| `/mid_enterprise_v2/api/watermark/query_process` | GET | `EnterpriseWatermarkQueryProcess` | `pan-desktop` | `task_id` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.Bg, 364042.Gc @ 8401130); 2739.js @ 118908` |
| `/mid_enterprise_v2/entmain/ai/chat/getusertype` | GET | `EntAiChatGetUserType` | `pan-desktop` | `cid` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.zz, 364042.wf @ 8404190); 9899.js @ 917731` |
| `/mid_enterprise_v2/entmain/ai/chat/globalrec` | GET | `EntAiChatGlobalRec` | `pan-desktop` | `is_first`, `switch_again`, `share_uk`, `cid` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.bq, 364042.k7 @ 8403054); 9899.js @ 907545` |
| `/mid_enterprise_v2/entmain/collect/batchaddcollect` | GET | `EnterpriseBatchAddCollect` | `pan-desktop` | `app_id=24029990`, `cid` | `errmsg`, `errno`, `request_id` | `EntBaiduNetdiskImageViewer.exe @ 0x140039580` |
| `/mid_enterprise_v2/entmain/collect/batchdelcollect` | GET | `EnterpriseBatchDelCollect` | `pan-desktop` | `app_id=24029990`, `cid` | `errmsg`, `errno`, `request_id` | `EntBaiduNetdiskImageViewer.exe @ 0x140039650` |
| `/mid_enterprise_v2/entmain/entconf/getconf` | GET | `EntConfGetConf` | `pan-desktop` | `type` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.Ox, 606350.FI @ 8399850); 1829.js @ 2898; 9058.js @ 23701` |
| `/mid_enterprise_v2/entmain/entconf/getp2pconf` | POST | `EntConfGetP2pConf` | `pan-desktop` | — | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 606940.zH); 3334.js @ 560228; 6134.js @ 22738` |
| `/mid_enterprise_v2/entmain/entconf/getuploadconf` | POST | `EntConfGetUploadConf` | `pan-desktop` | `cid` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 606940.Cn, 738071.MY @ 8411700; caller @ 7863750)` |
| `/mid_enterprise_v2/entmain/entconf/getuserconf` | GET | `EntConfGetUserConf` | `pan-desktop` | `set_type` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 985469.Gr @ 6301060, mod 917491.av; caller @ 7831900)` |
| `/mid_enterprise_v2/entmain/entconf/getyydconf` | GET | `EntConfGetYydConf` | `pan-desktop` | `cid` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 985469.H_ @ 6301170, mod 917491.K7); 9899.js @ 904022` |
| `/mid_enterprise_v2/entmain/entconf/setconf` | GET | `EntConfSetConf` | `pan-desktop` | `type`, `content` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 926982.MG, 606350.Fu @ 8399750); 1829.js @ 3026` |
| `/mid_enterprise_v2/entmain/entconf/setp2pconf` | POST | `EntConfSetP2pConf` | `pan-desktop` | `p2p_download_switch` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 606940.B4); 3334.js @ 560228; 6134.js @ 22795` |
| `/mid_enterprise_v2/entmain/entconf/setuploadconf` | POST | `EntConfSetUploadConf` | `pan-desktop` | `cid`, Form `upload_conf` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 606940.ex, 738071.Eu @ 8411650; caller @ 7863650)` |
| `/mid_enterprise_v2/entmain/entconf/setuserconf` | POST | `EntConfSetUserConf` | `pan-desktop` | `set_type`, `status` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 985469.Iq @ 6300950, mod 917491.OJ; caller @ 7832050)` |
| `/mid_enterprise_v2/entmain/entconf/setyydconf` | POST | `EntConfSetYydConf` | `pan-desktop` | `cid`, `yyd_open`, `main_page_open`, `doc_preview_open` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 985469.Rr @ 6301290, mod 917491.q7; caller @ 7832250)` |
| `/mid_enterprise_v2/entmain/operation/addoperation` | POST | `EntOperationAdd` | `pan-desktop` | Form `action_type`, Form `resource_id`, Form `resource_type`, Form `resource_extra` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 926982.I5, 606350.Iq @ 8400153); 8547.js @ 34820` |
| `/mid_enterprise_v2/entmain/search/queryuser` | GET | `EntSearchQueryUser` | `pan-desktop` | `query` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 926982.NX); 1503.js @ 8046, 17520` |
| `/mid_enterprise_v2/entmain/task/gettasklist` | GET | `EntTaskGetList` | `pan-desktop` | `act_name`, `from_device` | `data`, `errmsg`, `errno` | `core.asar:renderer.js (mod 719860.u3/pe/vz @ 8398866)` |
| `/mid_enterprise_v2/entmain/task/setstatus` | GET | `EntTaskSetStatus` | `pan-desktop` | `act_name`, `task_id`, `status` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js (mod 719860.uq/GP/UV @ 8399065)` |

## 14. OSTP / Multi-User Shared Spaces (`mid_mucw`)

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/ostp/file/comment/BatchCount` | POST | `OstpCommentBatchCount` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `fsIds`, JSON `shorturl`, JSON `comment_type` | `data`, `errno`, `show_msg` | `core.asar:574.js @ 127550, 6979.js @ 401668` |
| `/api/ostp/file/comment/add` | POST | `OstpCommentAdd` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `fsid`, JSON `content`, JSON `parent_id`, JSON `reply_to_uk`, JSON `index_info` | `data`, `errno`, `show_msg` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1358322` |
| `/api/ostp/file/comment/delete` | POST | `OstpCommentDelete` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `comment_id`, JSON `fsid` | `errmsg`, `errno`, `request_id` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1361141` |
| `/api/ostp/file/comment/list` | POST | `OstpCommentList` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `fsid`, JSON `need_total_count`, JSON `need_unread_count`, JSON `passback`, JSON `anchor_root_comment_id`, JSON `limit`, JSON `order_by`, JSON `desc`, JSON `at_me` | `data`, `errno`, `show_msg` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1359417` |
| `/api/ostp/file/comment/modify` | POST | `OstpCommentModify` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `fsid`, JSON `comment_id`, JSON `content` | `errmsg`, `errno`, `request_id` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1360730` |
| `/api/ostp/file/copy` | POST | `OstpFileCopy` | `pan-desktop` | Form `app_id`, Form `sharedSpaceId`, Form `async`, Form `filelist`, Form `ondup` | `data`, `errno`, `show_msg` | `core.asar:6931.js @ 222560, 277051` |
| `/api/ostp/file/list` | GET | `OstpFileList` | `pan-desktop` | `app_id=118511220`, `path_type=0`, `sharedSpaceId`, `path`, `page_index`, `page_size` | `data`, `errno`, `list` | `browserengine.dll @ 0x181846390, 0x1806d3830` |
| `/api/ostp/file/mediainfo` | GET | `OstpFileMediaInfo` | `pan-desktop` | `app_id=118511220`, `ehps=0`, `type`, `path`, `sharedSpaceId` | `errno`, `info` | `browserengine.dll @ 0x1805d4fe0` |
| `/api/ostp/file/metaByID` | GET | `OstpFileMetaById` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `file_list` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6298502; 1199.js @ 15920` |
| `/api/ostp/file/metaByPath` | GET | `OstpFileMetaByPath` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `filelist`, `need_video_meta` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6299553; 1199.js @ 15722; app.asar:file-vxTtJsaf.js @ 2615` |
| `/api/ostp/file/reddot/clear` | POST | `OstpReddotClear` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `reddot_type`, JSON `fsid` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6298134; 5911.js @ 663734; app.asar:webComponent-C_XsLJCh.js @ 1361141` |
| `/api/ostp/file/reddot/click` | POST | `OstpReddotClick` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `reddot_type`, JSON `fsid` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6295813; 5911.js @ 751458; app.asar:webComponent-C_XsLJCh.js @ 1361789` |
| `/api/ostp/file/reddot/get` | POST | `OstpReddotGet` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `biz_id` | `data`, `errno` | `core.asar:renderer.js @ 6295250, 7722028` |
| `/api/ostp/file/reddot/remove` | POST | `OstpReddotRemove` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `reddot_type`, JSON `comments`, JSON `dynamic_ids` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6294616; 2842.js @ 2074488; app.asar:webComponent-C_XsLJCh.js @ 1361500` |
| `/api/ostp/file/taskQuery` | GET | `OstpFileTaskQuery` | `pan-desktop` | `sharedSpaceId`, `task_id` | `data`, `errno`, `show_msg` | `core.asar:6931.js @ 222852, 277217` |
| `/api/ostp/file/unisearch` | GET | `OstpFileUnisearch` | `pan-desktop` | `app_id=118511220`, `query`, `sharedSpaceId`, `sharedSpaceIds`, `nums`, `cuid` | `data`, `errno` | `core.asar:renderer.js @ 6300244; 252.js @ 275665; 2842.js @ 2060701` |
| `/api/ostp/file/upload/create` | POST | `OstpCreateCommit` | `bnusdk-pan` | `a=commit`, `app_id=118511220`, Form `path`, Form `size`, Form `isdir`, Form `method`, Form `rtype`, Form `block_list`, Form `uploadid`, Form `local_ctime`, Form `local_mtime` | `ctime`, `errno`, `fs_id`, `md5`, `mtime`, `path`, `size` | `bnusdk.dll @ 0x18028bd30` |
| `/api/ostp/file/upload/precreate` | POST | `OstpPrecreate` | `bnusdk-pan` | `app_id=118511220`, Form `path`, Form `size`, Form `isdir`, Form `autoinit`, Form `method`, Form `rtype`, Form `block_list`, Form `content-md5`, Form `slice-md5`, Form `local_ctime`, Form `local_mtime` | `block_list`, `errno`, `return_type`, `uploadid` | `bnusdk.dll @ 0x18028dfa0` |
| `/api/ostp/msgcenter/msg/longchaindetail` | GET | `OstpMsgLongChainDetail` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `logid`, `type` | `data`, `errno` | `core.asar:renderer.js @ 6294805; 2842.js @ 3357194` |
| `/api/ostpproj/album/aiprocess` | POST | `OstpProjAlbumAiProcess` | `pan-desktop` | JSON `album_id`, JSON `photo_ids` | `data`, `errno`, `show_msg` | `core.asar:1199.js @ 20629; 8846.js @ 697637` |
| `/api/ostpproj/album/exchange` | POST | `OstpProjAlbumExchange` | `pan-desktop` | JSON `type`, JSON `privilege_id`, JSON `album_id` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 14883; 8846.js @ 721785` |
| `/api/ostpproj/album/export` | POST | `OstpProjAlbumExport` | `pan-desktop` | JSON `album_id`, JSON `export_all`, JSON `export_type`, JSON `path` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 14704, 23738, 30760` |
| `/api/ostpproj/album/heartbeat` | POST | `OstpProjAlbumHeartbeat` | `pan-desktop` | JSON `album_id` | `data`, `errno`, `show_msg` | `core.asar:8846.js @ 681826, 694586` |
| `/api/ostpproj/album/photoRetry` | POST | `OstpProjAlbumPhotoRetry` | `pan-desktop` | JSON `album_id`, JSON `photo_ids` | `data`, `errno`, `show_msg` | `core.asar:1199.js @ 19583; 4962.js @ 32237; 8846.js @ 716721` |
| `/api/ostpproj/album/photolist` | POST | `OstpProjAlbumPhotoList` | `pan-desktop` | JSON `album_id`, JSON `page`, JSON `page_size`, JSON `status` | `data`, `errno`, `show_msg` | `core.asar:1199.js @ 19762; 8846.js @ 702083` |
| `/api/ostpproj/album/photoset` | POST | `OstpProjAlbumPhotoSet` | `pan-desktop` | JSON `album_id`, JSON `photo_ids`, JSON `status` | `data`, `errno`, `show_msg` | `core.asar:1199.js @ 19941; 4962.js @ 30366, 31352` |
| `/api/ostpproj/album/projcreate` | POST | `OstpProjAlbumCreate` | `pan-desktop` | JSON `name`, JSON `album_type`, JSON `sharedSpaceId`, JSON `enable_workflow` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 15287; 8846.js @ 540351` |
| `/api/ostpproj/album/projdel` | POST | `OstpProjAlbumDelete` | `pan-desktop` | JSON `album_id` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 15986; 8846.js @ 610416` |
| `/api/ostpproj/album/projinfo` | POST | `OstpProjAlbumInfo` | `pan-desktop` | JSON `album_id` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 14145, 29749; 8846.js @ 698870` |
| `/api/ostpproj/album/projlist` | POST | `OstpProjAlbumList` | `pan-desktop` | JSON `num`, JSON `page`, JSON `orderby`, JSON `desc`, JSON `album_type` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 16167; 8846.js @ 608318` |
| `/api/ostpproj/album/projlivelink` | POST | `OstpProjAlbumLiveLink` | `pan-desktop` | `album_id` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 15600; 8846.js @ 549620` |
| `/api/ostpproj/album/projset` | POST | `OstpProjAlbumSet` | `pan-desktop` | JSON `album_id`, JSON `name`, JSON `enable_workflow` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 14500; 8846.js @ 704555, 705331` |
| `/api/ostpproj/album/taskquery` | POST | `OstpProjAlbumTaskQuery` | `pan-desktop` | `task_id` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 14538, 24096` |
| `/api/ostpproj/album/upgrade` | POST | `OstpProjAlbumUpgrade` | `pan-desktop` | `album_id` | `data`, `errno`, `show_msg` | `core.asar:4832.js @ 15058; 8846.js @ 664271` |
| `/api/ostpproj/capacity/info` | POST | `OstpProjCapacityInfo` | `pan-desktop` | Form `projid` | `errno`, `status`, `warningMessage` | `core.asar:8846.js @ 704215` |
| `/api/ostpproj/common/textriskcheck` | POST | `OstpProjTextRiskCheck` | `pan-desktop` | Form `texts` | `data`, `errno` | `core.asar:6931.js @ 224212, 282755` |
| `/api/ostpproj/guidetask/complete` | POST | `OstpProjGuideTaskComplete` | `pan-desktop` | `app_id=118511220`, Form `sharedSpaceId`, Form `task_type` | `errmsg`, `errno`, `request_id` | `core.asar:5911.js @ 712905` |
| `/api/ostpproj/guidetask/getall` | GET | `OstpProjGuideTaskGetAll` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId` | `data`, `errno` | `core.asar:5911.js @ 697857` |
| `/api/ostpproj/pick/studio/getMiniProgramInfo` | POST | `OstpProjPickGetMiniProgramInfo` | `pan-desktop` | Form `projectId` | `data`, `errno` | `core.asar:6931.js @ 223164, 286011` |
| `/api/ostpproj/pick/studio/projcreate` | POST | `OstpProjPickCreate` | `pan-desktop` | Form `name`, Form `path`, Form `pickProjModel`, Form `enpickpwd`, Form `pickpwd`, Form `freepicknum`, Form `encomment`, Form `isPickNotify`, Form `notifyPhone`, Form `downallorigin`, Form `createSource`, Form `enaddition`, Form `additionprice`, Form `enwatermark`, Form `watermarktype`, Form `watermarkalpha`, Form `watermarkgap`, Form `watermarkimgurl`, Form `watermarktext` | `data`, `errno` | `core.asar:6931.js @ 221957, 281063` |
| `/api/ostpproj/pick/studio/projset` | POST | `OstpProjPickSet` | `pan-desktop` | Form `projid`, Form `name`, Form `enpickpwd`, Form `pickpwd`, Form `freepicknum`, Form `notifyPhone`, Form `downallorigin`, Form `enaddition`, Form `additionprice`, Form `enwatermark`, Form `watermarktype`, Form `watermarkalpha`, Form `watermarkgap`, Form `watermarkimgurl`, Form `watermarktext` | `errmsg`, `errno`, `request_id` | `core.asar:6931.js @ 222267, 278628` |
| `/api/ostpproj/pick/studio/uploadimg` | POST | `OstpProjPickUploadImg` | `pan-desktop` | Form `projid`, Form `file_type`, Form `file`, Form `channel` | `errmsg`, `errno`, `request_id` | `core.asar:6931.js @ 223400, 283296` |
| `/mid_mucw/api/ostp/file/categoryList` | POST | `MucwFileCategoryList` | `pan-desktop` | `categories`, `app_id=118511220`, `path`, `recursion`, `order`, `desc`, `filter_risk`, `show_comment_info`, `sharedSpaceId`, `need_video_meta`, Form `categories`, Form `path`, Form `order`, Form `desc`, Form `show_comment_info`, Form `sharedSpaceId` | `data`, `errno`, `list` | `core.asar:renderer.js @ 6300161; 1199.js @ 14011` |
| `/mid_mucw/api/ostp/file/comment/list` | POST | `MucwCommentList` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `fsid`, JSON `need_total_count`, JSON `need_unread_count`, JSON `passback`, JSON `order_by`, JSON `desc`, JSON `only_indexed`, JSON `is_paginated` | `data`, `errno`, `show_msg` | `core.asar:574.js @ 126716; 6979.js @ 400834` |
| `/mid_mucw/api/ostp/file/copy` | POST | `MucwFileCopy` | `pan-desktop` | `sharedSpaceId`, `from_sharedSpaceId`, `from_app_id`, `app_id`, Form `async`, Form `filelist`, Form `ondup` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6299955; 1199.js @ 15448` |
| `/mid_mucw/api/ostp/file/copyNetdiskToSpace` | POST | `MucwCopyNetdiskToSpace` | `pan-desktop` | `sharedSpaceId`, `app_id`, Form `file_list`, Form `on_dup` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6299153; 1199.js @ 16128` |
| `/mid_mucw/api/ostp/file/delete` | POST | `MucwFileDelete` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `async`, Form `filelist` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6298613; 1199.js @ 14513` |
| `/mid_mucw/api/ostp/file/dirsize` | GET | `MucwFileDirSize` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `path` | `data`, `errno` | `app.asar:node_modules/@baidu/enterprise-components/dist/lib/file-vxTtJsaf.js @ 2615` |
| `/mid_mucw/api/ostp/file/list` | POST | `MucwFileList` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, Form `need_video_meta` | `data`, `errno`, `list` | `core.asar:renderer.js @ 6300075; 1199.js @ 13461` |
| `/mid_mucw/api/ostp/file/mkdir` | POST | `MucwFileMkdir` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, Form `ondup`, Form `path` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6298822; 1199.js @ 14961` |
| `/mid_mucw/api/ostp/file/move` | POST | `MucwFileMove` | `pan-desktop` | `sharedSpaceId`, `from_sharedSpaceId`, `from_app_id`, `app_id`, Form `async`, Form `filelist` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6299829; 1199.js @ 17304` |
| `/mid_mucw/api/ostp/file/recycle/clear` | GET | `MucwRecycleClear` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6300397; 1199.js @ 17735` |
| `/mid_mucw/api/ostp/file/recycle/delete` | POST | `MucwRecycleDelete` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `fidlist`, `async`, Form `sharedSpaceId`, Form `fidlist`, Form `async` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6300113; 1199.js @ 17055` |
| `/mid_mucw/api/ostp/file/recycle/list` | GET | `MucwRecycleList` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId` | `data`, `errno`, `list` | `core.asar:renderer.js @ 6299993; 1199.js @ 16659` |
| `/mid_mucw/api/ostp/file/recycle/restore` | POST | `MucwRecycleRestore` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `fidlist`, `async`, Form `sharedSpaceId`, Form `fidlist`, Form `async` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6299588; 1199.js @ 17579` |
| `/mid_mucw/api/ostp/file/rename` | POST | `MucwFileRename` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, Form `ondup`, Form `async`, Form `path`, Form `new_name` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6300693; 1199.js @ 14750` |
| `/mid_mucw/api/ostp/file/taskQuery` | GET | `MucwFileTaskQuery` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `task_id`, `operation_type` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6298901; 1199.js @ 15178; app.asar:file-vxTtJsaf.js @ 2615` |
| `/mid_mucw/api/ostp/file/zipfilecopy` | POST | `MucwZipFileCopy` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6298944; 8697.js @ 55529` |
| `/mid_mucw/api/ostp/file/zipfilelist` | POST | `MucwZipFileList` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId` | `data`, `errno`, `list` | `core.asar:renderer.js @ 6300550; 8697.js @ 56326` |
| `/mid_mucw/ostp/sharedspace/member/getinvitelink` | GET | `MucwGetInviteLink` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `sharedSpaceId`, `type` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6296485; 2768.js @ 148632` |
| `/mid_mucw/ostp/sharedspace/member/getinvitereward` | GET | `MucwGetInviteReward` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `sharedSpaceId` | `data`, `errno` | `core.asar:renderer.js @ 6297553, 7720187` |
| `/mid_mucw/ostp/sharedspace/member/list` | GET | `MucwMemberList` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `sharedSpaceId`, `status`, `order_by`, `desc` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6298662; 1746.js @ 133511, 150676` |
| `/mid_mucw/ostp/sharedspace/member/updateinvitelink` | POST | `MucwUpdateInviteLink` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `action`, `link_type`, `sharedSpaceId`, `default_expire_time`, Form `biz_id`, Form `action`, Form `link_type`, Form `sharedSpaceId`, Form `default_expire_time` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6297700; 2768.js @ 142793, 143911` |
| `/mid_mucw/ostp/sharedspace/modify` | POST | `MucwSharedSpaceModify` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `sharedSpaceId`, `sharedSpaceName`, `description`, Form `icon_data` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6296269; 5615.js @ 62584` |
| `/mid_mucw/ticket/api/allocatepack` | POST | `OstpAllocatePack` | `pan-desktop` | Form `sharedSpaceId`, Form `alloc_id`, Form `package_id`, Form `package_type`, Form `touk` | `errmsg`, `errno`, `request_id` | `core.asar (2-hop verified)` |
| `/mid_mucw/ticket/api/allocaterecord` | GET | `OstpAllocateRecord` | `pan-desktop` | `order_field`, `order_type` | `data`, `errno` | `core.asar (2-hop verified)` |
| `/mid_mucw/ticket/api/getallpackages` | GET | `OstpGetAllPackages` | `pan-desktop` | `filter_type`, `order_field`, `order_type` | `data`, `errno`, `server_time` | `core.asar (2-hop verified)` |
| `/mucwlog/add` | POST | `MucwLogAdd` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, JSON `op_uk`, JSON `fs_id`, JSON `path`, JSON `op_type`, JSON `op_time` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6299070; 1423.js @ 16096` |
| `/mucwlog/fileopcount` | GET | `MucwLogFileOpCount` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `fs_id` | `data`, `errno` | `app.asar:node_modules/@baidu/enterprise-components/dist/lib/file-vxTtJsaf.js @ 2615` |
| `/mucwlog/list` | POST | `MucwLogList` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `start_time`, `end_time`, `page`, `nums`, `fs_id`, Form `target_uks`, Form `op_types` | `data`, `errno` | `core.asar:renderer.js @ 6297377, 6300733; 5911.js @ 661315` |
| `/ostp/sharedspace/add` | POST | `OstpSharedSpaceAdd` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `sharedSpaceName`, `description`, `req_source`, `icon_color`, Form `icon_data` | `data`, `errmsg`, `errno`, `show_msg` | `core.asar:renderer.js @ 6295465; 2842.js @ 3014469; 5615.js @ 62584` |
| `/ostp/sharedspace/bos/stsauth` | GET | `OstpBosStsAuth` | `pan-desktop` | `bucket_name` | `bos_token_info`, `data`, `errno` | `core.asar:1199.js @ 20279; 8846.js @ 635333` |
| `/ostp/sharedspace/getspacefile` | POST | `OstpGetSpaceFile` | `pan-desktop` | `app_id=118511220`, `sharedSpaceId`, `code` | `data`, `errno` | `core.asar:renderer.js @ 6299789; 6931.js @ 319094` |
| `/ostp/sharedspace/member/earliestsharedspaceinfo` | GET | `OstpEarliestSharedSpaceInfo` | `pan-desktop` | `biz_id=1`, `has_joined` | `data`, `errmsg`, `errno`, `show_msg` | `core.asar:renderer.js @ 6295656; 7799.js @ 123827` |
| `/ostp/sharedspace/member/getallsharedspaceinfo` | POST | `OstpGetAllSharedSpaceInfo` | `pan-desktop` | `app_id=118511220`, Form `biz_id` | `data`, `errno` | `browserengine.dll @ 0x1806d4850, 0x1806d49b0` |
| `/ostp/sharedspace/member/getcategory` | GET | `OstpMemberGetCategory` | `pan-desktop` | `app_id=118511220` | `data`, `errno` | `core.asar:renderer.js @ 6295147; 5911.js @ 680102` |
| `/ostp/sharedspace/member/list` | GET | `OstpMemberList` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `sharedSpaceId`, `status` | `data`, `errno`, `show_msg` | `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1358741` |
| `/ostp/sharedspace/member/onesharedspaceinfo` | GET | `OstpOneSharedSpaceInfo` | `pan-desktop` | `sharedSpaceId` | `data`, `errno` | `core.asar:renderer.js @ 6295953; 252.js @ 357074` |
| `/ostp/sharedspace/member/queryInviteInfo` | GET | `OstpQueryInviteInfo` | `pan-desktop` | `app_id=118511220` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1805c57c0, 0x181846320` |
| `/ostp/sharedspace/member/quit` | POST | `OstpMemberQuit` | `pan-desktop` | Form `biz_id`, Form `sharedSpaceId`, Form `optype`, Form `uks` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6297875; 4753.js @ 99602` |
| `/ostp/sharedspace/member/update` | POST | `OstpMemberUpdate` | `pan-desktop` | `app_id=118511220`, `biz_id=1`, `sharedSpaceId`, Form `biz_id`, Form `member_uk`, Form `user_name` | `errmsg`, `errno`, `request_id` | `core.asar:renderer.js @ 6298535; 1746.js @ 133679; 4753.js @ 100761` |
| `/ostp/sharedspace/teamshare` | POST | `OstpTeamShare` | `pan-desktop` | `app_id=118511220`, Form `path_list`, Form `member_type`, Form `expire_time`, Form `to_path`, Form `schannel`, Form `sharedSpaceId` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6299695; 6931.js @ 328064` |

## 15. DSS Push, Remote Commands & Browser Invoker

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/invoker/ack` | GET | `InvokerAck` | `pan-desktop` | `browserId`, `deviceId`, `seq` | `download_info`, `errno` | `browserengine.dll @ 0x1807085b0` |
| `/api/invoker/check` | GET | `InvokerCheck` | `pan-desktop` | `browserId`, `seq` | `errno`, `status` | `core.asar:renderer.js @ 29153; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 27704; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 27592` |
| `/api/invoker/get` | GET | `InvokerGet` | `pan-desktop` | `t` | `browserId`, `errno` | `core.asar:renderer.js @ 25985; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 24536; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 24424` |
| `/api/invoker/online` | GET | `InvokerOnline` | `pan-desktop` | `browserId` | `errno`, `online`, `version` | `core.asar:renderer.js @ 30813; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 29366; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 29258` |
| `/api/invoker/register` | GET | `InvokerRegister` | `pan-desktop` | `browserId`, `deviceId` | `errno` | `browserengine.dll @ 0x1806fd040` |
| `/api/invoker/send` | POST | `InvokerSend` | `pan-desktop` | Form `browserId`, Form `downloadInfo` | `errno`, `seq`, `status` | `core.asar:renderer.js @ 26796; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 25347; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 25235` |
| `/rest/2.0/dss/channel` | POST | `DssChannelPushPublic` | `dss-push` | `method=pushpublic`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `device_token`, Form `msg` | `errno`, `request_id` | `browserengine.dll @ 0x180663950, 0x180663e90` |
| `/rest/2.0/dss/channel` | POST | `DssChannelReport` | `dss-push` | `method=report`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `device_token`, Form `device_version`, Form `channel_id`, Form `bind_uid` | `errno`, `request_id` | `browserengine.dll @ 0x18066ea30, 0x18066f1a0` |
| `/rest/2.0/dss/channel` | POST | `DssChannelSetSwitch` | `dss-push` | `method=setswitch`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `device_token`, Form `type`, Form `business_position`, Form `business_switch` | `errno` | `browserengine.dll @ 0x18066fec0, 0x180670ac0` |
| `/rest/2.0/dss/collaborativepush` | POST | `DssCollaborativePushReport` | `dss-push` | `method=report`, `appid=1981342`, Form `device_id`, Form `push_id`, Form `device_token`, Form `behavior`, Form `st`, Form `sign`, Form `channel`, Form `bswitch` | `errno`, `request_id` | `browserengine.dll @ 0x18065be70, 0x18065c8a0` |
| `/rest/2.0/dss/command` | POST | `DssCommandDelete` | `dss-push` | `method=delete`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `task_ids` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1806677d0, 0x1806718f0` |
| `/rest/2.0/dss/command` | POST | `DssCommandFetch` | `dss-push` | `method=fetch`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `device_token`, Form `limit` | `cmdinfo`, `command_list`, `error_code` | `browserengine.dll @ 0x180674870` |
| `/rest/2.0/dss/command` | POST | `DssCommandPublish` | `dss-push` | `method=publish`, `appid=1981342`, `bdstoken`, Form `src`, Form `device_id`, Form `cmdinfo` | `errno`, `taskids` | `browserengine.dll @ 0x18066a0c0, 0x18066a800` |
| `/rest/2.0/dss/command` | POST | `DssCommandResume` | `dss-push` | `method=resume`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `task_ids` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x18066b4f0, 0x18066c860` |
| `/rest/2.0/dss/command` | POST | `DssCommandSuspend` | `dss-push` | `method=suspend`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `task_ids` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180677480, 0x180678810` |
| `/rest/2.0/dss/device` | POST | `DssDeviceBind` | `dss-push` | `appid=1981342`, `method`, Form `device_id`, Form `device_token`, Form `desc` | `errno`, `request_id` | `browserengine.dll @ 0x1805c5d80, 0x18065aaf0, 0x18065b130` |
| `/rest/2.0/dss/device` | POST | `DssDeviceList` | `dss-push` | `method=list`, `appid=1981342`, `bdstoken`, Form `start`, Form `limit` | `device_list`, `error_code` | `browserengine.dll @ 0x18065fc90` |
| `/rest/2.0/dss/device` | POST | `DssDeviceModify` | `dss-push` | `method=modify`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `desc` | `errno` | `browserengine.dll @ 0x180662630, 0x180662b30` |
| `/rest/2.0/dss/device` | POST | `DssDeviceRegister` | `dss-push` | `method=register`, `type`, Form `device_type`, Form `device_addr` | `device_id`, `device_token`, `error_code` | `browserengine.dll @ 0x180659780` |
| `/rest/2.0/dss/device` | POST | `DssDeviceVersion` | `dss-push` | `method=version`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `device_token`, Form `device_version` | `errno`, `request_id` | `browserengine.dll @ 0x1806612a0, 0x180661910` |
| `/rest/2.0/dss/online` | POST | `DssOnlineReport` | `dss-push` | `method=report`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `device_token`, Form `online`, Form `feedback` | `error_code`, `request_id` | `browserengine.dll @ 0x18065d8f0` |
| `/rest/2.0/dss/task` | POST | `DssTaskListByTime` | `dss-push` | `method=listbytime`, `appid=1981342`, `bdstoken`, Form `start`, Form `limit`, Form `mtime`, Form `device_id`, Form `status` | `errno`, `last_mtime`, `taskinfo` | `browserengine.dll @ 0x18067c590, 0x18067cc40` |
| `/rest/2.0/dss/task` | POST | `DssTaskListByUser` | `dss-push` | `method=listbyuser`, `appid=1981342`, `bdstoken`, Form `start`, Form `limit`, Form `device_id`, Form `status` | `errno`, `taskinfo`, `total_cnt` | `browserengine.dll @ 0x18067fa70, 0x1806800a0` |
| `/rest/2.0/dss/task` | POST | `DssTaskReport` | `dss-push` | `method=report`, `appid=1981342`, `bdstoken`, Form `device_id`, Form `device_token`, Form `taskinfo` | `errno` | `browserengine.dll @ 0x1806813c0, 0x180682630` |
| `https://channel.api.duapp.com/rest/2.0/channel` | POST | `ChannelCreateGroup` | `external` | `appid`, `name` | `error_code`, `response_params` | `channelpcsdk.dll @ 0x180019fc0, 0x180018050, 0x180019a40` |
| `https://channel.api.duapp.com/rest/2.0/channel/channel` | POST | `ChannelToken` | `external` | — | `error_code`, `response_params` | `channelpcsdk.dll @ 0x180018ba0, 0x180019a40, 0x180019fc0, 0x180019510, 0x18001c930` |
| `https://channel.api.duapp.com/rest/2.0/channel/{channel_id}` | POST | `ChannelGroupBind` | `external` | Form `gid` | `error_code`, `response_params` | `channelpcsdk.dll @ 0x180018f30, 0x180018050, 0x180019fc0, 0x1800197b0` |
| `https://channel.api.duapp.com/rest/2.0/channel/{channel_id}` | POST | `ChannelGroupInfo` | `external` | Form `gid` | `error_code`, `response_params` | `channelpcsdk.dll @ 0x180019210, 0x180018050, 0x180019fc0, 0x1800197b0` |
| `https://channel.api.duapp.com/rest/2.0/channel/{channel_id}` | POST | `ChannelGroupList` | `external` | — | `error_code`, `response_params` | `channelpcsdk.dll @ 0x180019380, 0x180019a40, 0x180019fc0, 0x1800197b0` |
| `https://channel.api.duapp.com/rest/2.0/channel/{channel_id}` | POST | `ChannelGroupUnbind` | `external` | Form `gid` | `error_code`, `response_params` | `channelpcsdk.dll @ 0x1800190a0, 0x180018050, 0x180019fc0, 0x1800197b0` |
| `https://channel.api.duapp.com/rest/2.0/channel/{channel_id}` | POST | `ChannelUnbind` | `external` | — | `error_code`, `response_params` | `channelpcsdk.dll @ 0x180018da0, 0x180019a40, 0x180019fc0, 0x1800197b0` |

## 16. Activities, Coins, Notifications & Recommendations

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/act/api/activityentry` | GET | `ActActivityEntry` | `pan-desktop` | — | `errno`, `popup_list` | `core.asar:renderer.js @ 7891523` |
| `/act/api/conf` | GET | `ActConf` | `pan-desktop` | `conf_key`, `method`, `channel` | `data`, `errno` | `browserengine.dll @ 0x180adfdf0` |
| `/act/v2/bchannel/list` | GET | `ActBchannelList` | `pan-desktop` | — | `data`, `errno`, `list` | `browserengine.dll @ 0x180adfdf0` |
| `/act/v2/component/prizelistv2` | GET | `ActPrizeListV2` | `pan-desktop` | `ptid`, `page`, `limit`, `conf_key` | `data`, `errno` | `core.asar:renderer.js @ 6307012` |
| `/act/v2/component/storageget` | GET | `ActStorageGet` | `pan-desktop` | `keys`, `tid`, `ptid` | `data`, `errno` | `core.asar:2842.js @ 2160564` |
| `/act/v2/uinfo/get` | GET | `ActUinfoGet` | `pan-desktop` | `action` | `data`, `errno`, `show_msg` | `core.asar:renderer.js @ 6312638` |
| `/api/get/template` | GET | `GetTemplate` | `pan-desktop` | — | `bdstoken`, `data`, `errmsg`, `errno` | `core.asar:main.js @ 69624` |
| `/api/taskscore/tasksave` | POST | `TaskScoreSave` | `pan-desktop` | Form `uk`, Form `task_id`, Form `time`, Form `task_from`, Form `token` | `data`, `errmsg`, `errno` | `core.asar:2842.js @ 2160842` |
| `/coins/center/home` | GET | `CoinsCenterHome` | `pan-desktop` | `ptype`, `is_pc` | `data`, `errno` | `core.asar:renderer.js @ 6306725` |
| `/coins/center/signinaward` | GET | `CoinsSignInAward` | `pan-desktop` | `day` | `data`, `errno`, `error` | `core.asar:renderer.js @ 6306944` |
| `/coins/center/signinv2` | GET | `CoinsSignInV2` | `pan-desktop` | `is_pc` | `data`, `errno`, `error` | `core.asar:renderer.js @ 6306811` |
| `/coins/pc/signinlist` | GET | `CoinsSignInList` | `pan-desktop` | — | `data`, `errno`, `error` | `core.asar:renderer.js @ 6306882` |
| `/notice/newnum` | GET | `NoticeNewNum` | `pan-desktop` | — | `data`, `errno`, `num` | `browserengine.dll @ 0x180adfdf0` |
| `/recommend/query/list` | POST | `RecommendQueryList` | `pan-desktop` | JSON `scenes` | `data`, `errno` | `core.asar:renderer.js @ 6311488` |
| `/recommend/yunyiduo/personal` | GET | `RecommendYunyiduoPersonal` | `pan-desktop` | — | `data`, `errmsg`, `errno` | `core.asar:renderer.js @ 6314291` |
| `/reward/center/filterlist` | GET | `RewardCenterFilterList` | `pan-desktop` | `version` | `data`, `errno` | `core.asar:renderer.js @ 6316475` |
| `/reward/center/list` | GET | `RewardCenterList` | `pan-desktop` | — | `data`, `errno` | `core.asar:renderer.js @ 6317071` |
| `/reward/center/participate` | POST | `RewardCenterParticipate` | `pan-desktop` | JSON `task_id` | `data`, `errno` | `core.asar:renderer.js @ 6317363` |
| `/reward/center/report` | POST | `RewardCenterReport` | `pan-desktop` | JSON `task_id` | `data`, `errno` | `core.asar:renderer.js @ 6317161` |
| `/reward/center/unparticipate` | POST | `RewardCenterUnparticipate` | `pan-desktop` | JSON `task_id` | `data`, `errno` | `core.asar:renderer.js @ 6317556` |

## 17. Config, Updates, P2P Signaling, Risk & Telemetry

| Endpoint | Method | Rust Struct | Profile | Request Variables (Query / Body) | Response Fields | Source |
|---|---|---|---|---|---|---|
| `/api/cfginvoke` | POST | `CfgInvoke` | `pan-desktop` | `type` | `cfg`, `cfg_check`, `errno`, `ret_data` | `browserengine.dll @ 0x18034f0a0, 0x18034f0e0, 0x18034f2c0` |
| `/api/checkurlrisk` | POST | `ConfigCheckUrlRisk` | `pan-desktop` | JSON `url` | `auth_code`, `error_no` | `core.asar/2731.js` |
| `/api/device/list` | GET | `ConfigDeviceList` | `pan-desktop` | `type` | `count`, `errno`, `list` | `core.asar/renderer.js (mod 926982 VA), core.asar/9899.js` |
| `/api/filterconfig` | GET | `ConfigFilterConfig` | `pan-desktop` | `scene` | `errno`, `filter_dimensions` | `core.asar/renderer.js (mod 685027 z9_ / nc), core.asar/1441.js` |
| `/api/getsyscfg` | GET | `ConfigGetSysCfg` | `pan-desktop` | `cfg_category_keys`, `version` | `errno` | `core.asar/renderer.js (mod 685027 LoH, mod 958501), video_player.asar/main.js` |
| `/api/log/report/contentFe` | POST | `ConfigContentFeLogReport` | `pan-desktop` | JSON `payload` | `errmsg`, `errno`, `request_id` | `core.asar/renderer.js @ 7668517` |
| `/api/multidevice/check` | POST | `MultiDeviceCheck` | `pan-desktop` | Form `scene`, Form `noreport`, Form `noreportScenes`, Form `gatewaylimit` | `data`, `errno` | `browserengine.dll @ 0x1806b2360, 0x1806b3100` |
| `/api/multidevice/multispacereport` | POST | `MultiDeviceMultiSpaceReport` | `pan-desktop` | JSON `share_space_id`, JSON `biz_id` | `errmsg`, `errno`, `request_id` | `core.asar/renderer.js (mod 471054 U), core.asar/3271.js` |
| `/api/ndocpc/clickreport` | POST | `NdocpcClickReport` | `pan-desktop` | JSON `semclickid`, JSON `action`, JSON `click_url` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e79020, 0x180e797d0` |
| `/api/ostpecommerce/queryapplyinfo` | POST | `OstpEcommerceQueryApplyInfo` | `pan-desktop` | — | `data`, `errno` | `core.asar/6931.js` |
| `/api/report/bad` | POST | `ReportBad` | `pan-desktop` | Form `tpl`, Form `feture`, Form `item_id`, Form `item_url`, Form `item_uk`, Form `report_type` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e41560, 0x180e422f0` |
| `/api/report/device` | POST | `ConfigReportDevice` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `util.dll @ 0x18004c0d0, 0x18004c240` |
| `/api/riskcheck` | POST | `ConfigRiskCheck` | `pan-desktop` | `appid`, `clienttype`, `time`, `sign`, `event_type`, `check_type`, JSON `text_list` | `check_result`, `errno` | `core.asar/renderer.js (mod 948879 IQ, @ 7679950), video_player.asar/main.js` |
| `/api/version/getlatestversion` | GET | `GetLatestVersion` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x18141bc22` |
| `/cms/config` | GET | `CmsConfigQuery` | `pan-desktop` | `method=query` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1805a05a0, 0x180b86fa0` |
| `/cms/fgid` | GET | `CmsFgidQuery` | `pan-desktop` | `method=query`, `path`, `version`, `cr_cnt`, `clienttype`, `version_app`, `context`, `revision` | `errno`, `fgid` | `browserengine.dll @ 0x180902700` |
| `/cms/hashinfo` | GET | `CmsHashInfoQuery` | `pan-desktop` | `method=query` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1807ff980` |
| `/cms/netmonitor` | GET | `CmsNetMonitorQuery` | `pan-desktop` | `method=query` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x18074ab50` |
| `/cms/push` | POST | `CmsPushUp` | `pan-desktop` | `method=up` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1805b68b0` |
| `/cms/resource` | GET | `CmsResourceQuery` | `pan-desktop` | `method=query` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1805dfd80` |
| `/cms/resource` | POST | `CmsResourceReport` | `pan-desktop` | `method=report` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1805dfd80` |
| `/disk/cmsdata` | GET | `ConfigDiskCmsData` | `pan-desktop` | `do`, `ch` | `content`, `errno` | `core.asar/renderer.js @ 33758, app.asar/@baidu/disk-im-core/lib/index.min.js` |
| `/feed/hotlist` | GET | `FeedHotList` | `pan-desktop` | `num` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180db7180` |
| `/pop/blockerror` | GET | `PopBlockError` | `external` | `fgid`, `blockid`, `uk` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1801ef890` |
| `/pop/checkspeed` | GET | `PopCheckSpeed` | `external` | `version` | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x180fcf010, 0x180774970` |
| `/pop/checkupload` | POST | `PopCheckUpload` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x180e086c0, 0x180fcf010, 0x180774970` |
| `/pop/dpdata` | POST | `PopDpData` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x180fcf010, 0x180774970` |
| `/pop/tpdata` | POST | `PopTpData` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1810da3b0` |
| `/rest/2.0/flowdetection` | GET | `FlowDetection` | `pan-desktop` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x18140e07d, 0x180774970` |
| `/rest/2.0/xpan/device` | GET | `XpanDeviceCheckBind` | `pan-desktop` | `method=checkbind`, `need_ext_info=1`, `access_token`, `device_id` | `errno`, `ext_info` | `browserengine.dll @ 0x1809effa0` |
| `/rest/2.0/xpan/device` | POST | `XpanDeviceIotConfigQuery` | `pan-desktop` | `method=iotconfigquery`, `config_channel=iot_upan`, JSON `vendor_id`, JSON `product_id`, JSON `capacity`, JSON `serial_no` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1809eee90, 0x1809ef120` |
| `/rest/2.0/xpan/device` | POST | `XpanDeviceSetExt` | `pan-desktop` | `method=setext`, `access_token`, `device_id`, Form `ext_kvs` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x1809f0a80, 0x1809f0f60` |
| `/rest/2.0/xpan/file` | POST | `XpanFileCreate` | `pan-desktop` | `method=create`, `isdir`, `access_token`, `app_id`, `dp-logid`, Form `path`, Form `size`, Form `uploadid`, Form `target_path`, Form `block_list`, Form `uploadsign`, Form `local_ctime`, Form `local_mtime` | `errmsg`, `errno`, `request_id` | `app.asar/@baidu/wp-upload/src/xhr/index.js, app.asar/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js` |
| `/rest/2.0/xpan/file` | POST | `XpanFilePrecreate` | `pan-desktop` | `method=precreate`, `access_token`, `app_id`, `dp-logid`, Form `path`, Form `autoinit`, Form `target_path`, Form `block_list`, Form `uploadid`, Form `uploadsign`, Form `local_ctime`, Form `local_mtime` | `errmsg`, `errno`, `request_id` | `app.asar/@baidu/wp-upload/src/xhr/index.js, app.asar/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js` |
| `/rest/2.0/xpan/fx/product` | POST | `XpanFxProduct` | `pan-desktop` | `method`, Form `bussid`, Form `scene_type`, Form `timestamp`, Form `fx_uk`, Form `scene_id`, Form `sign` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e456d0, 0x180e45e00` |
| `/rest/2.0/xpan/fx/user` | POST | `XpanFxUser` | `pan-desktop` | `method`, Form `bussid`, Form `fx_uk` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e44910, 0x180e44ca0` |
| `/riskdetect/check` | POST | `ConfigRiskDetectCheck` | `pan-desktop` | — | `data`, `errno` | `core.asar/2842.js @ 2965295, core.asar/main.js` |
| `/xep/getcfg` | GET | `XepGetCfg` | `pan-desktop` | `app=netdisk`, `type=2`, `os` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180e72290, util.dll` |
| `http://180.76.76.200/v3/resolve` | GET | `SpeechHttpDnsResolve` | `external` | `account_id`, `dn`, `t`, `sign` | `errmsg`, `errno`, `request_id` | `SpeechSDK.dll @ 0x1806f6e00` |
| `http://nj.t.bcsp2p.baidu.com/router` | GET | `P2pRouter` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x18140ae7f` |
| `http://nj.t.bcsp2p.baidu.com:8827/pop/query_pop` | GET | `P2pQueryPop` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x18140d253, 0x180779460, 0x180ebc810` |
| `http://pop.pcsnetwork.netdisk.baidu.com/pop/probe_v6_addr` | GET | `P2pProbeIpv6Addr` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll` |
| `http://report.jomoce.baidu.com/wangpan/report` | POST | `JomoceWangpanReport` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x181406a0a, 0x180442330, 0x1805a0080` |
| `http://update.pan.baidu.com/autoupdate` | GET | `UpdateAutoUpdate` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x1807e1460, KernelUpdate.exe @ 0x1400fc7b0` |
| `http://update.pan.baidu.com/statistics` | POST | `UpdateStatistics` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x180442330, 0x1805a0080` |
| `https://alltbcsp2p.baidu.com/pop/query_pop` | GET | `P2pAlltQueryPop` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x180e0ba21` |
| `https://alltbcsp2p.baidu.com/seed` | GET | `P2pAlltSeed` | `external` | — | `errmsg`, `errno`, `request_id` | `kernel.dll @ 0x180fede56` |
| `https://diskapi.baidu.com/rest/2.0/netdisk/log` | POST | `MinosNetdiskLogSet` | `external` | `method=set` | `errmsg`, `errno`, `request_id` | `minosagent.dll @ 0x1804be7a0` |
| `https://diskapi.baidu.com/rest/2.0/netdisk/timestamp` | GET | `DiskApiTimestampGet` | `external` | `method=get` | `errno`, `timestamp` | `minosagent.dll, HelpUtility.exe` |
| `https://diskapi.baidu.com/rest/2.0/netdisk/timestamp` | GET | `MinosNetdiskTimestampGet` | `external` | `method=get` | `errno`, `timestamp` | `minosagent.dll @ 0x1804c2500, 0x1800b7080` |
| `https://diskapi.baidu.com/traces/set` | POST | `DiskApiTracesSet` | `external` | — | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180989120, YunLogic.dll @ 0x18061a157` |
| `https://httpsdns.baidu.com/v4/resolve` | GET | `HttpDnsResolve` | `external` | `dn`, `account_id`, `t`, `sign` | `errmsg`, `errno`, `request_id` | `minosagent.dll` |
| `https://mse.baidu.com/echo.fcgi` | GET | `SpeechMseEcho` | `external` | — | `errmsg`, `errno`, `request_id` | `SpeechSDK.dll @ 0x180c9a270` |
| `https://netdiskstry.baidu.com/api/2/minidump/` | POST | `SentryClientMinidump` | `external` | `sentry_key` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180298ef0` |
| `https://netdiskstry.baidu.com/api/4/minidump/` | POST | `SentryPluginMinidump` | `external` | `sentry_key` | `errmsg`, `errno`, `request_id` | `browserengine.dll @ 0x180299390` |
| `https://nsclick.baidu.com/v.gif` | GET | `NsclickBeacon` | `external` | — | `errmsg`, `errno`, `request_id` | `logonbd.dll @ 0x1803852d0` |
| `https://passport.baidu.com/v3/api/device/windowsreport` | POST | `PassportWindowsDeviceReport` | `passport` | JSON `payload` | `errmsg`, `errno`, `request_id` | `logonbd.dll @ 0x180369c20` |
| `https://upl.baidu.com/offline/tob/registe` | POST | `SpeechOfflineTobRegister` | `external` | — | `errmsg`, `errno`, `request_id` | `SpeechSDK.dll @ 0x18070f900` |
| `https://vop.baidu.com/echo.fcgi` | GET | `SpeechVopEcho` | `external` | — | `errmsg`, `errno`, `request_id` | `SpeechSDK.dll @ 0x180c9a290` |
| `https://vse.baidu.com/echo.fcgi` | GET | `SpeechVseEcho` | `external` | — | `errmsg`, `errno`, `request_id` | `SpeechSDK.dll @ 0x180641090, 0x1806410f0, 0x1806411b0, 0x180643af0` |
| `https://vse.baidu.com/v2` | POST | `SpeechVseV2` | `external` | — | `errmsg`, `errno`, `request_id` | `SpeechSDK.dll @ 0x1806a1d90` |

## Excluded Non-API, Alias & Dead URLs

The entries below appeared in earlier static string scrapes or older revisions of this catalog but were verified via raw ASAR call-site analysis and IDA Pro decompilation to be non-API routes, prefix helpers, local IPC keys, false regex matches, dead constant-table strings, or superseded unprefixed aliases of typed endpoints above.

### Non-API String Prefixes, CORS Lists, Local IPC & False Matches
- `/api/certuser` — string-prefix helper in `core.asar:renderer.js` (`mod 719860`); real sub-endpoints are typed under `/api/certuser/*` and `/mid_enterprise_v2/api/certuser/*`.
- `/mid_enterprise_v2/api/enterprise` — base-prefix constant in `core.asar:renderer.js` (`mod 917491`, `mod 926982`).
- `/api/ostpproj/album` — prefix only; zero bare occurrences outside `/api/ostpproj/album/*`.
- `/share/init` — webview URL pathname check only (`core.asar:1468.js @ 405802`).
- `/video/list` — false substring match of `/recommend/video/list`.
- `/video/netdisk-subtitle` — CORS/Referer header-injection prefix list in `core.asar:main.js` (no HTTP call sites).
- `/sync/selective_sync_black_list`, `/sync/sync_dir_list`, `/sync/sync_root_path`, `/sync/sync_user_path`, `/sync/synchronizing_file_list` — local IPC keys (`/ipcdata/sync/*`) in `entsyncengine.dll`, not HTTP endpoints.

### Browser / Webview HTML Pages (Opened Externally or in `tabWebView`)
- `/aiphoto/download`, `/aiphoto/verify` — opened via `shell.openExternal` / `tabWebView`.
- `/simple/convert/exceltopdf`, `/simple/convert/imgtoword`, `/simple/convert/pdftoword`, `/simple/convert/ppttopdf`, `/simple/convert/wordtopdf`, `/simple/convert/imgcompress`, `/simple/convert/imgtoexcel`, `/simple/convert/imgtopdf`, `https://aiconvert.baidu.com/simple/convert`, `https://aiconvert.baidu.com/simple/convert/imgtoword` — opened via `openTransformBrowser`.
- `/aitools/uploadimg` — UI tool webview entry (`?key=ai_tools_ocr`).
- `/busprint/picWeb/transfer`, `/busprint/web/transfer` — `tabWebView` / `_blank` HTML URLs.
- `https://pan.baidu.com/work/recyclebin?from=guanjia#/recyclebin/list` — web UI URL in `entsyncengine.dll`.
- `https://nj.t.bcsp2p.baidu.com/res/static/thirdparty/conncet.jpg`, `https://pan.baidu.com/res/static/thirdparty/connect.jpg` — static connectivity-probe images.

### Dead Constant-Table-Only URLs (Zero Callers)
- `/aipic/image/getLabelUsers` — `core.asar:renderer.js` (`mod 685027`) constant table only, unexported and uncalled.
- `/richsearch/autosubtitle/export` — `core.asar:renderer.js` (`mod 685027`) / `video_player.asar` (`mod 69817`) constant table only, unexported and uncalled.
- `/cms/nat` — zero strings and zero references in `kernel.dll`.

### Superseded Unprefixed / Short / Truncated Aliases (Typed Under Canonical Wire Paths Above)
- `/pcs/file`, `/pcs/file?method=download` -> `/rest/2.0/pcs/file` (`LocateDownload`, `PcsFileDownload`, `EnterprisePcsFileDownload`, `PcsBatchDownload`).
- `/pcs/thumbnail` -> `https://pcsdata.baidu.com/rest/2.0/pcs/thumbnail` (`PcsThumbnailGenerate`).
- `/msg/msgread`, `/msg/unreadmsglist` -> `/aiknowledgeapi/msg/msgread`, `/aiknowledgeapi/msg/unreadmsglist`.
- `/share/create`, `/share/establish` -> `/fcbnote/share/create`, `/fcbnote/share/establish`.
- `/sharedir/{adduser,deluser,getuser,quit}`, `/api/enterprise/sharedir/{batchadduser,batchdeluser,transadmin}` -> `/mid_enterprise_v2/api/enterprise/sharedir/*`.
- `/ticket/api/{getallvalidcombos,gettrypackinfo,trypackage}` -> `/mid_enterprise_v2/ticket/api/*`.
- `/api/certuser/{getcertpay,querycode}` -> `/mid_enterprise_v2/api/certuser/*`.
- `/api/knowledge/{doclist,import,repositories}` -> `/mid_enterprise_v2/api/knowledge/*`.
- `/api/enterprise/log/file/addrecord`, `/api/enterprise/log/following/{list,onefilerecord}`, `/api/enterprise/organization/{checkuserknowledge,querynamecardinfo}`, `/entmain/ai/chat/{getusertype,globalrec}`, `/entmain/entconf/{getp2pconf,getuploadconf,setp2pconf,setuploadconf}`, `/entmain/operation/addoperation`, `/entmain/search/queryuser`, `/entmain/task/{gettasklist,setstatus}` -> `/mid_enterprise_v2/...`.
