// Interactive Baidu Netdisk signing, devuid/RC4, AES slice key/IV, extra signs, and upload chunking calculator.
// Reads protocol salts and version strings directly from `SPEC.constants` and `SPEC.client_version`.
// Includes pure-JS SHA-1 and SHA-256 fallbacks so it works even over non-HTTPS `http://` origins.
(function() {
  const CRC32_TABLE = (() => {
    const table = new Uint32Array(256);
    for (let i = 0; i < 256; i++) {
      let c = i;
      for (let k = 0; k < 8; k++) c = (c & 1) ? (0xEDB88320 ^ (c >>> 1)) : (c >>> 1);
      table[i] = c >>> 0;
    }
    return table;
  })();

  function crc32(str) {
    const bytes = new TextEncoder().encode(str);
    let c = 0xFFFFFFFF;
    for (const b of bytes) c = CRC32_TABLE[(c ^ b) & 0xFF] ^ (c >>> 8);
    return (c ^ 0xFFFFFFFF) >>> 0;
  }

  function rc4(keyBytes, dataBytes) {
    const s = new Uint8Array(256);
    for (let i = 0; i < 256; i++) s[i] = i;
    let j = 0;
    for (let i = 0; i < 256; i++) {
      j = (j + s[i] + keyBytes[i % keyBytes.length]) & 0xFF;
      [s[i], s[j]] = [s[j], s[i]];
    }
    const out = new Uint8Array(dataBytes.length);
    let i = 0;
    j = 0;
    for (let n = 0; n < dataBytes.length; n++) {
      i = (i + 1) & 0xFF;
      j = (j + s[i]) & 0xFF;
      [s[i], s[j]] = [s[j], s[i]];
      out[n] = dataBytes[n] ^ s[(s[i] + s[j]) & 0xFF];
    }
    return out;
  }

  function rotr(x, n) { return (x >>> n) | (x << (32 - n)); }
  function rotl(x, n) { return (x << n) | (x >>> (32 - n)); }

  function sha1Fallback(bytes) {
    const bitLen = bytes.length * 8;
    const padLen = ((bytes.length + 9 + 63) & ~63);
    const msg = new Uint8Array(padLen);
    msg.set(bytes);
    msg[bytes.length] = 0x80;
    const view = new DataView(msg.buffer);
    view.setUint32(padLen - 8, Math.floor(bitLen / 0x100000000), false);
    view.setUint32(padLen - 4, bitLen >>> 0, false);

    let h0 = 0x67452301, h1 = 0xEFCDAB89, h2 = 0x98BADCFE, h3 = 0x10325476, h4 = 0xC3D2E1F0;
    const w = new Uint32Array(80);
    for (let off = 0; off < padLen; off += 64) {
      for (let i = 0; i < 16; i++) w[i] = view.getUint32(off + i * 4, false);
      for (let i = 16; i < 80; i++) w[i] = rotl(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
      let a = h0, b = h1, c = h2, d = h3, e = h4;
      for (let i = 0; i < 80; i++) {
        let f, k;
        if (i < 20) { f = (b & c) | (~b & d); k = 0x5A827999; }
        else if (i < 40) { f = b ^ c ^ d; k = 0x6ED9EBA1; }
        else if (i < 60) { f = (b & c) | (b & d) | (c & d); k = 0x8F1BBCDC; }
        else { f = b ^ c ^ d; k = 0xCA62C1D6; }
        const tmp = (rotl(a, 5) + f + e + k + w[i]) >>> 0;
        e = d; d = c; c = rotl(b, 30) >>> 0; b = a; a = tmp;
      }
      h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0; h4 = (h4 + e) >>> 0;
    }
    return [h0, h1, h2, h3, h4].map((v) => v.toString(16).padStart(8, "0")).join("");
  }

  function sha256Fallback(bytes) {
    const K = [
      0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
      0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
      0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
      0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
      0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
      0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
      0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
      0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2,
    ];
    const bitLen = bytes.length * 8;
    const padLen = ((bytes.length + 9 + 63) & ~63);
    const msg = new Uint8Array(padLen);
    msg.set(bytes);
    msg[bytes.length] = 0x80;
    const view = new DataView(msg.buffer);
    view.setUint32(padLen - 8, Math.floor(bitLen / 0x100000000), false);
    view.setUint32(padLen - 4, bitLen >>> 0, false);

    let h = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    const w = new Uint32Array(64);
    for (let off = 0; off < padLen; off += 64) {
      for (let i = 0; i < 16; i++) w[i] = view.getUint32(off + i * 4, false);
      for (let i = 16; i < 64; i++) {
        const s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >>> 3);
        const s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >>> 10);
        w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
      }
      let [a, b, c, d, e, f, g, hh] = h;
      for (let i = 0; i < 64; i++) {
        const S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
        const ch = (e & f) ^ (~e & g);
        const t1 = (hh + S1 + ch + K[i] + w[i]) >>> 0;
        const S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
        const maj = (a & b) ^ (a & c) ^ (b & c);
        const t2 = (S0 + maj) >>> 0;
        hh = g; g = f; f = e; e = (d + t1) >>> 0; d = c; c = b; b = a; a = (t1 + t2) >>> 0;
      }
      h = [(h[0]+a)>>>0,(h[1]+b)>>>0,(h[2]+c)>>>0,(h[3]+d)>>>0,(h[4]+e)>>>0,(h[5]+f)>>>0,(h[6]+g)>>>0,(h[7]+hh)>>>0];
    }
    return h.map((v) => v.toString(16).padStart(8, "0")).join("");
  }

  async function shaHex(algo, str) {
    const bytes = new TextEncoder().encode(str);
    if (globalThis.crypto && globalThis.crypto.subtle) {
      const buf = await globalThis.crypto.subtle.digest(algo, bytes);
      return Array.from(new Uint8Array(buf)).map((b) => b.toString(16).padStart(2, "0")).join("");
    }
    return algo === "SHA-256" ? sha256Fallback(bytes) : sha1Fallback(bytes);
  }

  function sha1Raw(bytes) {
    const hex = sha1Fallback(bytes);
    const out = new Uint8Array(20);
    for (let i = 0; i < 20; i++) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
    return out;
  }

  function hmacSha1Hex(keyStr, msgStr) {
    const enc = new TextEncoder();
    const keyBytes = enc.encode(keyStr);
    const msgBytes = enc.encode(msgStr);
    const block = new Uint8Array(64);
    if (keyBytes.length > 64) {
      block.set(sha1Raw(keyBytes));
    } else {
      block.set(keyBytes);
    }
    const inner = new Uint8Array(64 + msgBytes.length);
    const outer = new Uint8Array(64 + 20);
    for (let i = 0; i < 64; i++) {
      inner[i] = block[i] ^ 0x36;
      outer[i] = block[i] ^ 0x5c;
    }
    inner.set(msgBytes, 64);
    outer.set(sha1Raw(inner), 64);
    return sha1Fallback(outer);
  }

  function md5Hex(str) {
    const bytes = new TextEncoder().encode(str);
    const n = bytes.length;
    const wordsLen = (((n + 8) >>> 6) + 1) << 4;
    const w = new Uint32Array(wordsLen);
    for (let i = 0; i < n; i++) w[i >>> 2] |= bytes[i] << ((i & 3) << 3);
    w[n >>> 2] |= 0x80 << ((n & 3) << 3);
    w[wordsLen - 2] = (n << 3) >>> 0;
    w[wordsLen - 1] = (n >>> 29) >>> 0;
    const K = new Uint32Array(64);
    for (let i = 0; i < 64; i++) K[i] = Math.floor(Math.abs(Math.sin(i + 1)) * 0x100000000) >>> 0;
    const S = [
      7,12,17,22,7,12,17,22,7,12,17,22,7,12,17,22,
      5,9,14,20,5,9,14,20,5,9,14,20,5,9,14,20,
      4,11,16,23,4,11,16,23,4,11,16,23,4,11,16,23,
      6,10,15,21,6,10,15,21,6,10,15,21,6,10,15,21,
    ];
    let a0 = 0x67452301, b0 = 0xefcdab89, c0 = 0x98badcfe, d0 = 0x10325476;
    for (let i = 0; i < wordsLen; i += 16) {
      let A = a0, B = b0, C = c0, D = d0;
      for (let j = 0; j < 64; j++) {
        let F, g;
        if (j < 16) { F = (B & C) | (~B & D); g = j; }
        else if (j < 32) { F = (D & B) | (~D & C); g = (5 * j + 1) & 15; }
        else if (j < 48) { F = B ^ C ^ D; g = (3 * j + 5) & 15; }
        else { F = C ^ (B | ~D); g = (7 * j) & 15; }
        const tmp = D; D = C; C = B;
        const x = (A + F + K[j] + w[i + g]) >>> 0;
        B = (B + ((x << S[j]) | (x >>> (32 - S[j])))) >>> 0;
        A = tmp;
      }
      a0 = (a0 + A) >>> 0; b0 = (b0 + B) >>> 0; c0 = (c0 + C) >>> 0; d0 = (d0 + D) >>> 0;
    }
    return [a0, b0, c0, d0].map((v) =>
      [v & 0xff, (v >>> 8) & 0xff, (v >>> 16) & 0xff, (v >>> 24) & 0xff]
        .map((b) => b.toString(16).padStart(2, "0")).join("")
    ).join("");
  }

  function escHtml(s) {
    return String(s ?? "").replace(/[&<>"']/g, (c) => ({
      "&": "&amp;",
      "<": "&lt;",
      ">": "&gt;",
      '"': "&quot;",
      "'": "&#39;",
    }[c]));
  }

  let calcTab = "signing";

  window.APIDOC_CALCULATOR = {
    render(mount, spec) {
      const constVal = (name, fallback) =>
        (spec.constants || []).find((c) => c.name === name)?.value || fallback;
      const rand2Salt = constVal("RAND2_SALT", "");
      const kernelDefaultSk = constVal("KERNEL_DEFAULT_SK", "");
      const previewSalt = constVal("PREVIEW_RAND_SALT", "");
      const passportSignKey = constVal("PASSPORT_SIGN_KEY", "");
      const xpanFxSalt = constVal("XPAN_FX_SIGN_SALT", "");
      const videoWallSalt = constVal("VIDEOWALL_SIGN_SALT", "");
      const dssCollabSalt = constVal("DSS_COLLAB_SIGN_SALT", "");
      const taskscoreSalt = constVal("TASKSCORE_SIGN_SALT", "");
      const reportDeviceHmacKey = constVal("REPORT_DEVICE_HMAC_KEY", "");
      const appVer = spec.client_version || "8.11.2.101";

      const copySvg = `<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="5.2" y="5.2" width="8.3" height="8.3" rx="1.4"/><path d="M10.8 5.2V3.6a1.1 1.1 0 0 0-1.1-1.1H3.6a1.1 1.1 0 0 0-1.1 1.1v6.1a1.1 1.1 0 0 0 1.1 1.1h1.6"/></svg>`;
      const checkSvg = `<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13 4.5 6.5 11 3.2 7.8"/></svg>`;

      const copyValue = (text, btn) => {
        const done = () => {
          const prev = btn.innerHTML;
          btn.innerHTML = `${checkSvg}${btn.dataset.lbl ? "<span>Copied</span>" : ""}`;
          btn.style.color = "#34d399";
          setTimeout(() => {
            btn.innerHTML = prev;
            btn.style.color = "";
          }, 1300);
        };
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(text).then(done).catch(done);
        } else {
          const ta = document.createElement("textarea");
          ta.value = text;
          ta.style.position = "fixed";
          ta.style.opacity = "0";
          document.body.appendChild(ta);
          ta.select();
          try { document.execCommand("copy"); } catch {}
          ta.remove();
          done();
        }
      };

      mount.innerHTML = `
        <div class="apidoc-calc">
          <div class="apidoc-calc-hdr">
            <h3>Interactive Calculator</h3>
            <div class="apidoc-calc-tabs" id="calc-tabs">
              <button type="button" data-t="signing" class="${calcTab === "signing" ? "active" : ""}">Desktop Signing</button>
              <button type="button" data-t="devuid" class="${calcTab === "devuid" ? "active" : ""}">devuid + RC4</button>
              <button type="button" data-t="transit" class="${calcTab === "transit" ? "active" : ""}">AES Slice Key/IV</button>
              <button type="button" data-t="extra" class="${calcTab === "extra" ? "active" : ""}">Passport &amp; Extra</button>
              <button type="button" data-t="sapi" class="${calcTab === "sapi" ? "active" : ""}">SAPI &amp; Device</button>
              <button type="button" data-t="chunks" class="${calcTab === "chunks" ? "active" : ""}">Upload Chunking</button>
            </div>
          </div>
          <div id="calc-body"></div>
          <div class="apidoc-calc-out">
            <div class="apidoc-calc-out-hdr">
              <span>Live Computed Outputs</span>
              <button type="button" class="apidoc-calc-copy" id="calc-copy-all" data-lbl="1">${copySvg}<span>Copy all</span></button>
            </div>
            <div id="calc-out"></div>
          </div>
        </div>
      `;

      const $id = (id) => document.getElementById(id);

      function renderOutputs(rows) {
        const out = $id("calc-out");
        if (!out) return;
        const padLen = Math.max(...rows.map(([k]) => k.length), 8);
        const allText = rows.map(([k, v]) => `${k.padEnd(padLen)} = ${v}`).join("\n");
        const copyAllBtn = $id("calc-copy-all");
        if (copyAllBtn) {
          copyAllBtn.onclick = () => copyValue(allText, copyAllBtn);
        }
        out.innerHTML = rows.map(([k, v], i) => `
          <div class="apidoc-calc-row">
            <div class="apidoc-calc-kv">
              <span class="apidoc-calc-k">${escHtml(k)}</span>
              <span class="apidoc-calc-v">${escHtml(v)}</span>
            </div>
            <button type="button" class="apidoc-calc-copy" data-idx="${i}" aria-label="Copy ${escHtml(k)}">${copySvg}</button>
          </div>
        `).join("");
        out.querySelectorAll("button[data-idx]").forEach((btn) => {
          const val = rows[Number(btn.dataset.idx)][1];
          btn.addEventListener("click", () => copyValue(val, btn));
        });
      }

      async function runCalc() {
        const out = $id("calc-out");
        if (!out) return;
        try {
          if (calcTab === "signing") {
            const bduss = $id("c-bduss").value;
            const uk = $id("c-uk").value.trim();
            const sk = $id("c-sk").value;
            const devuid = $id("c-devuid").value.trim();
            const time = $id("c-time").value.trim();
            const ru32 = $id("c-ru32").value.trim();
            const bsha = await shaHex("SHA-1", bduss);
            const rand = await shaHex("SHA-1", `${bsha}${uk}${sk}${time}${devuid}`);
            const rand2 = await shaHex("SHA-1", `${bsha}${uk}${sk}${time}${devuid}8${rand2Salt}${appVer}`);
            const krand = await shaHex("SHA-1", `${bsha}${uk}${sk || kernelDefaultSk}${time}${devuid}`);
            const logid = encodeURIComponent(btoa(`${time},${ru32}`));
            const prev = md5Hex(`${bduss}${previewSalt}${time}`);
            renderOutputs([
              ["rand", rand],
              ["rand2", rand2],
              ["kernel_rand", krand],
              ["logid", logid],
              ["preview_rand", prev],
            ]);
          } else if (calcTab === "devuid") {
            const pcc = $id("c-pccode").value.trim().toUpperCase();
            const pg = $id("c-pcguid").value.trim();
            const pre = pcc.slice(0, 24);
            const crc = crc32(`BDIMXV2-O_${pre}00000000-${pg}`).toString(16).toUpperCase().padStart(8, "0");
            const devuid = `BDIMXV2-O_${pre}${crc}-${pg}`;
            let sk = "<invalid base64>";
            try {
              const bytes = Uint8Array.from(atob($id("c-uinfo").value.trim()), (c) => c.charCodeAt(0));
              sk = new TextDecoder().decode(rc4(new TextEncoder().encode($id("c-rc4uk").value.trim()), bytes));
            } catch {}
            renderOutputs([
              ["crc32", `0x${crc}`],
              ["devuid", devuid],
              ["sign_key", sk],
            ]);
          } else if (calcTab === "transit") {
            const k = $id("c-ek").value;
            const iv = $id("c-iv").value;
            const bits = parseInt($id("c-bits").value, 10) || 128;
            const sidx = $id("c-sidx").value.trim();
            const kh = await shaHex("SHA-256", `${k}${sidx}`);
            const ivh = await shaHex("SHA-256", `${iv}${sidx}`);
            const hexChars = Math.min(64, Math.max(32, (bits / 8) * 2));
            renderOutputs([
              [`aes_key (${bits}-bit)`, kh.slice(0, hexChars)],
              ["aes_iv (128-bit)", ivh.slice(0, 32)],
            ]);
          } else if (calcTab === "extra") {
            const paramsRaw = $id("c-psig-params").value.trim();
            const pairs = paramsRaw.split("&").map((s) => s.trim()).filter(Boolean).sort();
            const passportSig = md5Hex(`${pairs.join("&")}&sign_key=${passportSignKey}`);
            const ts = $id("c-ets").value.trim();
            const devId = $id("c-edev").value.trim();
            const ak = $id("c-eak").value;
            const sk = $id("c-esk").value;
            const fxSign = md5Hex(`10${ts}${xpanFxSalt}`);
            const vwSign = md5Hex(`${ts}${videoWallSalt}`);
            const dssSign = md5Hex(`${devId}_${ts}${dssCollabSalt}`);
            const thirdSign = await shaHex("SHA-1", `${sk}${ts}${ak}`);
            renderOutputs([
              ["passport_sig", passportSig],
              ["xpan_fx_sign", fxSign],
              ["videowall_sign", vwSign],
              ["dss_collab_sign", dssSign],
              ["third_ticket_sign", thirdSign],
            ]);
          } else if (calcTab === "sapi") {
            const sapiRaw = $id("c-sapi-params").value.trim();
            const sapiKey = $id("c-sapi-key").value;
            const sapiPairs = sapiRaw
              .split("&")
              .map((s) => s.trim())
              .filter(Boolean)
              .map((kv) => {
                const idx = kv.indexOf("=");
                return idx >= 0 ? [kv.slice(0, idx), kv.slice(idx + 1)] : [kv, ""];
              })
              .filter(([k]) => k !== "sign_key")
              .sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
            const sapiPreimage = sapiPairs.map(([k, v]) => `${k}=${v}&`).join("") + `sign_key=${sapiKey}`;
            const sapiSig = md5Hex(sapiPreimage);

            const advSk = $id("c-adv-sk").value;
            const advTsMs = $id("c-adv-tsms").value.trim();
            const advPid = $id("c-adv-pid").value.trim();
            const pcsAdvSign = `${advTsMs}:${md5Hex(`${advSk}${advTsMs}${advPid}`)}`;

            const actBduss = $id("c-act-bduss").value;
            const actTs = $id("c-act-ts").value.trim();
            const activityEntryRand = md5Hex(`${actBduss}${previewSalt}${actTs}`);

            const tsTaskId = $id("c-ts-taskid").value.trim();
            const tsUk = $id("c-ts-uk").value.trim();
            const tsRand = $id("c-ts-rand").value.trim();
            const taskscoreToken = md5Hex(`${tsTaskId}_${tsUk}_${tsRand}_${actTs}_${taskscoreSalt}`);

            const rdCt = $id("c-rd-ct").value.trim();
            const rdCh = $id("c-rd-ch").value.trim();
            const rdDev = $id("c-rd-dev").value.trim();
            const reportDeviceSign = hmacSha1Hex(reportDeviceHmacKey, `${rdCt}${rdCh}${rdDev}${actTs}`);

            renderOutputs([
              ["sapi_sig", sapiSig],
              ["pcs_adv_sign", pcsAdvSign],
              ["activity_entry_rand", activityEntryRand],
              ["taskscore_token", taskscoreToken],
              ["report_device_sign", reportDeviceSign],
            ]);
          } else {
            const sizeBytes = Number($id("c-fsize").value.trim()) || 0;
            const MiB = 1024 * 1024;
            let chunk = 4 * MiB;
            while (sizeBytes > chunk * 1024) chunk *= 2;
            const count = sizeBytes === 0 ? 1 : Math.ceil(sizeBytes / chunk);
            const sliceLen = Math.min(sizeBytes, 256 * 1024);
            renderOutputs([
              ["chunk_size_bytes", `${chunk} (${chunk / MiB} MiB)`],
              ["block_count", String(count)],
              ["slice_md5_bytes", `${sliceLen} (first min(file_size, 256 KiB))`],
            ]);
          }
        } catch (err) {
          out.innerHTML = `<div class="calc-out-row"><span style="color:#fb7185">Error: ${escHtml(err.message)}</span></div>`;
        }
      }

      function mountCalcTab() {
        const body = $id("calc-body");
        if (calcTab === "signing") {
          body.innerHTML = `<div class="calc-grid">
            <div class="field"><label for="c-bduss">BDUSS</label><input id="c-bduss" value="EXAMPLE_BDUSS_VALUE" /></div>
            <div class="field"><label for="c-uk">uk</label><input id="c-uk" value="1234567890" /></div>
            <div class="field"><label for="c-sk">sign_key</label><input id="c-sk" value="example_session_sign_key" /></div>
            <div class="field"><label for="c-time">time (Unix secs)</label><input id="c-time" value="1700000000" /></div>
            <div class="field field-wide"><label for="c-devuid">devuid</label><input id="c-devuid" value="BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D" /></div>
            <div class="field"><label for="c-ru32">rand_u32 (logid)</label><input id="c-ru32" value="123456" /></div>
          </div>`;
        } else if (calcTab === "devuid") {
          body.innerHTML = `<div class="calc-grid">
            <div class="field"><label for="c-pccode">pc_code (32 uppercase hex)</label><input id="c-pccode" value="A1B2C3D4E5F6478990123456789ABCDE" /></div>
            <div class="field"><label for="c-pcguid">pc_guid</label><input id="c-pcguid" value="C_0-D_0-M_001122334455-V_1A2B3C4D" /></div>
            <div class="field"><label for="c-rc4uk">uk (RC4 key)</label><input id="c-rc4uk" value="1234567890" /></div>
            <div class="field"><label for="c-uinfo">uinfo (Base64 RC4)</label><input id="c-uinfo" value="r1SUbCg2dx637GoaYd61fmMXwVgR8aXO" /></div>
          </div>`;
        } else if (calcTab === "transit") {
          body.innerHTML = `<div class="calc-grid">
            <div class="field"><label for="c-ek">encrypt_key.key</label><input id="c-ek" value="mykey" /></div>
            <div class="field"><label for="c-iv">encrypt_key.algorithm_iv</label><input id="c-iv" value="myiv" /></div>
            <div class="field"><label for="c-bits">algorithm_bit (128|192|256)</label><input id="c-bits" value="128" /></div>
            <div class="field"><label for="c-sidx">slice_idx</label><input id="c-sidx" value="0" /></div>
          </div>`;
        } else if (calcTab === "extra") {
          body.innerHTML = `<div class="calc-grid">
            <div class="field field-wide"><label for="c-psig-params">Passport form k=v pairs (&amp;-separated)</label><input id="c-psig-params" value="appid=1&bduss=EXAMPLE_BDUSS_VALUE&ptoken=EXAMPLE_PTOKEN&return_type=1&tpl=netdisk&tpl_list=netdisk" /></div>
            <div class="field"><label for="c-ets">timestamp (fx / videowall / dss / thirdcreate)</label><input id="c-ets" value="1700000000" /></div>
            <div class="field"><label for="c-edev">device_id (dss_collab_sign)</label><input id="c-edev" value="dev_987654" /></div>
            <div class="field"><label for="c-eak">thirdticket_ak</label><input id="c-eak" value="EXAMPLE_AK" /></div>
            <div class="field"><label for="c-esk">thirdticket_secret_key</label><input id="c-esk" value="EXAMPLE_SECRET" /></div>
          </div>`;
        } else if (calcTab === "sapi") {
          body.innerHTML = `<div class="calc-grid">
            <div class="field field-wide"><label for="c-sapi-params">SAPI form k=v pairs (&amp;-separated)</label><input id="c-sapi-params" value="tpl=netdisk&appid=1&sign_key=ignored" /></div>
            <div class="field"><label for="c-sapi-key">sapi sign_key</label><input id="c-sapi-key" value="EXAMPLE_SAPI_KEY" /></div>
            <div class="field"><label for="c-act-ts">unix_secs (activity / taskscore / device)</label><input id="c-act-ts" value="1700000000" /></div>
            <div class="field"><label for="c-adv-sk">pcs/adv sk</label><input id="c-adv-sk" value="EXAMPLE_SK" /></div>
            <div class="field"><label for="c-adv-tsms">pcs/adv timestamp_ms</label><input id="c-adv-tsms" value="1700000000000" /></div>
            <div class="field"><label for="c-adv-pid">pcs/adv pid</label><input id="c-adv-pid" value="10045" /></div>
            <div class="field"><label for="c-act-bduss">BDUSS (activity_entry_rand)</label><input id="c-act-bduss" value="EXAMPLE_BDUSS_VALUE" /></div>
            <div class="field"><label for="c-ts-taskid">task_id (taskscore)</label><input id="c-ts-taskid" value="task_1" /></div>
            <div class="field"><label for="c-ts-uk">uk (taskscore)</label><input id="c-ts-uk" value="1234567890" /></div>
            <div class="field"><label for="c-ts-rand">desktop_rand (taskscore)</label><input id="c-ts-rand" value="RAND_HEX" /></div>
            <div class="field"><label for="c-rd-ct">clienttype (report/device)</label><input id="c-rd-ct" value="8" /></div>
            <div class="field field-wide"><label for="c-rd-ch">channel (report/device)</label><input id="c-rd-ch" value="Windows_10.0.22631_Uniyunguanjia_netdisk_00000000000000000000000040000001" /></div>
            <div class="field field-wide"><label for="c-rd-dev">device_id (report/device)</label><input id="c-rd-dev" value="BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D" /></div>
          </div>`;
        } else {
          body.innerHTML = `<div class="calc-grid">
            <div class="field field-wide"><label for="c-fsize">file_size (bytes)</label><input id="c-fsize" value="5368709120" /></div>
          </div>`;
        }
        body.querySelectorAll("input").forEach((inp) => inp.addEventListener("input", runCalc));
        runCalc();
      }

      $id("calc-tabs").querySelectorAll("button").forEach((btn) =>
        btn.addEventListener("click", () => {
          calcTab = btn.dataset.t;
          $id("calc-tabs").querySelectorAll("button").forEach((x) => x.classList.toggle("active", x === btn));
          mountCalcTab();
        })
      );
      mountCalcTab();
    },
  };
})();
