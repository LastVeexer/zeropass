#!/usr/bin/env python3
"""Generate ZeroPass v1.0 mockup HTML pages from shared CSS. Output: out/*.html"""
import pathlib, re

ROOT = pathlib.Path(__file__).resolve().parent.parent  # docs/design
OUT = ROOT / "mockups"
OUT.mkdir(exist_ok=True)
CSS = (ROOT / "tokens" / "zeropass.css").read_text()

# Lucide-style stroke icons (24x24 viewBox)
ICONS = {
 "lock": '<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>',
 "unlock": '<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 7.9-1"/>',
 "shield": '<path d="M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6z"/>',
 "shield-check": '<path d="M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6z"/><path d="m9 12 2 2 4-4"/>',
 "key": '<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9M17 6l3 3M15 8l2 2"/>',
 "search": '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
 "plus": '<path d="M12 5v14M5 12h14"/>',
 "copy": '<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h8"/>',
 "eye": '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
 "eye-off": '<path d="M3 3l18 18M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4.1M6.6 6.6C3.8 8.4 2 12 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6M9.9 9.9a3 3 0 0 0 4.2 4.2"/>',
 "refresh": '<path d="M21 12a9 9 0 0 1-15.4 6.4L3 16M3 12a9 9 0 0 1 15.4-6.4L21 8M21 3v5h-5M3 21v-5h5"/>',
 "settings": '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
 "trash": '<path d="M3 6h18M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/>',
 "star": '<path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2L12 17.3 6.5 20.2l1-6.2L3 9.6l6.2-.9z"/>',
 "globe": '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
 "note": '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6M8 13h8M8 17h5"/>',
 "grid": '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
 "user": '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
 "download": '<path d="M12 3v12M7 10l5 5 5-5M4 21h16"/>',
 "upload": '<path d="M12 21V9M7 14l5-5 5 5M4 3h16"/>',
 "clock": '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
 "check": '<path d="M5 12.5 10 17 19 7"/>',
 "alert": '<path d="M12 3 2 20h20z"/><path d="M12 10v4M12 17.5v.01"/>',
 "info": '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.01"/>',
 "x": '<path d="M6 6l12 12M18 6 6 18"/>',
 "external": '<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>',
 "wand": '<path d="m15 4 1 2 2 1-2 1-1 2-1-2-2-1 2-1zM4 20 14 10M19 12l.6 1.4L21 14l-1.4.6L19 16l-.6-1.4L17 14l1.4-.6z"/>',
 "archive": '<rect x="3" y="4" width="18" height="5" rx="1"/><path d="M5 9v10a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9M10 13h4"/>',
 "more": '<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
 "edit": '<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="m13.5 6.5 4 4"/>',
 "chev-down": '<path d="m6 9 6 6 6-6"/>',
 "chev-right": '<path d="m9 6 6 6-6 6"/>',
 "chev-left": '<path d="m15 6-6 6 6 6"/>',
 "printer": '<path d="M6 9V3h12v6M6 18H4a1 1 0 0 1-1-1v-6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v6a1 1 0 0 1-1 1h-2"/><rect x="6" y="14" width="12" height="7" rx="1"/>',
 "server": '<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5v.01M7 16.5v.01"/>',
 "sparkle": '<path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M6 18l2.5-2.5M15.5 8.5 18 6"/>',
 "file": '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6"/>',
 "smartphone": '<rect x="6" y="2" width="12" height="20" rx="2"/><path d="M11 18h2"/>',
 "palette": '<circle cx="12" cy="12" r="9"/><circle cx="8" cy="10" r="1"/><circle cx="12" cy="7.5" r="1"/><circle cx="16" cy="10" r="1"/><path d="M12 21a3 3 0 0 1 0-6h2a3 3 0 0 0 3-3"/>',
 "menu": '<path d="M4 6h16M4 12h16M4 18h16"/>',
}

def ic(name, cls=""):
    return f'<svg class="icon {cls}" viewBox="0 0 24 24">{ICONS[name]}</svg>'

def pw(s):
    """Colour password glyphs: digits / symbols."""
    out = []
    for ch in s:
        e = {"<": "&lt;", ">": "&gt;", "&": "&amp;"}.get(ch, ch)
        if ch.isdigit(): out.append(f'<span class="d">{e}</span>')
        elif not ch.isalnum(): out.append(f'<span class="s">{e}</span>')
        else: out.append(e)
    return '<span class="pw">' + "".join(out) + "</span>"

def ring(frac, size=22):
    r = 9; c = 2 * 3.14159 * r
    return (f'<svg class="ring" viewBox="0 0 22 22" style="width:{size}px;height:{size}px"><circle class="bg" cx="11" cy="11" r="{r}"/>'
            f'<circle class="fg" cx="11" cy="11" r="{r}" stroke-dasharray="{c:.1f}" stroke-dashoffset="{c*(1-frac):.1f}"/></svg>')

def page(name, body, theme="dark", extra_css=""):
    html = f"""<!doctype html><html lang="id" data-theme="{theme}"><head><meta charset="utf-8">
<title>ZeroPass — {name}</title><style>{CSS}{extra_css}</style></head><body>{body}</body></html>"""
    (OUT / f"{name}.html").write_text(html)

# ---------------- shared data ----------------
ENTRIES = [
    ("GitHub", "last.dev@gmail.com", "#24292F", "G", True),
    ("Gmail", "last.dev@gmail.com", "#D93025", "M", True),
    ("Tailscale", "last.dev@gmail.com", "#3B3F4A", "T", False),
    ("Tokopedia", "081234•••789", "#03AC0E", "T", False),
    ("KlikBCA", "LASTDEV01", "#0060AF", "B", False),
    ("Netflix", "keluarga@gmail.com", "#B20710", "N", False),
    ("Router rumah", "admin", "#6B5BD6", "R", False),
    ("Steam", "lastplays", "#1B2838", "S", False),
]

def sidebar(active="all", trial_timer="4:12"):
    def nav(key, icon, label, count=""):
        on = " on" if key == active else ""
        c = f'<span class="count">{count}</span>' if count else ""
        return f'<div class="nav-item{on}">{ic(icon)}<span>{label}</span>{c}</div>'
    return f"""
<aside class="sidebar">
  <div class="brand"><div class="logo">{ic("shield")}</div>ZeroPass</div>
  {nav("all","grid","Semua item","42")}
  {nav("fav","star","Favorit","6")}
  <div class="nav-label"><h4>Tipe</h4></div>
  {nav("login","globe","Login","37")}
  {nav("note","note","Catatan aman","5")}
  <div class="nav-sep"></div>
  {nav("gen","wand","Generator")}
  {nav("backup","archive","Backup & ekspor")}
  {nav("trash","trash","Tempat sampah","2")}
  {nav("settings","settings","Pengaturan")}
  <div class="lockbox">
    <div class="timer">{ic("clock","sm")}<span>Auto-lock dalam {trial_timer}</span></div>
    <div class="btn btn-secondary block">{ic("lock","sm")}Kunci vault <span class="kbd" style="margin-left:auto">Ctrl L</span></div>
  </div>
</aside>"""

def list_col(selected="GitHub", query=None):
    head_search = (f'<div class="input focus">{ic("search")}<span class="val">{query}<span class="caret"></span></span><span class="kbd">Esc</span></div>'
                   if query else f'<div class="input">{ic("search")}<span class="ph">Cari di vault…</span><span class="kbd">/</span></div>')
    items = []
    rows = ENTRIES
    if query:
        rows = [e for e in ENTRIES if query.lower() in (e[0] + e[1]).lower()]
    for title, sub, color, letter, fav in rows:
        on = " on" if title == selected else ""
        t = title; s = sub
        if query:
            t = re.sub(f"({re.escape(query)})", r"<mark>\1</mark>", t, flags=re.I)
            s = re.sub(f"({re.escape(query)})", r"<mark>\1</mark>", s, flags=re.I)
        star = ic("star", "sm star") if fav else ""
        items.append(f'<div class="item{on}"><div class="tile" style="background:{color}">{letter}</div>'
                     f'<div class="txt"><div class="t">{t}</div><div class="s">{s}</div></div>{star}</div>')
    if not query:
        items.insert(2, '<div class="list-group"><h4>A – Z</h4></div>')
        items.insert(0, '<div class="list-group"><h4>Favorit</h4></div>')
        items.append(f'<div class="item"><div class="tile note">{ic("note","sm")}</div><div class="txt"><div class="t">Wi-Fi tamu</div><div class="s">Catatan aman</div></div></div>')
    count = f"{len(rows)} hasil" if query else "42 item"
    return f"""
<section class="list-col">
  <div class="list-head">
    <div class="row"><h3>Semua item</h3><div class="btn btn-primary sm">{ic("plus","sm")}Baru</div></div>
    {head_search}
    <div class="row"><span class="hint">{count}</span><span class="hint">Urut: Nama {ic("chev-down","sm")}</span></div>
  </div>
  <div class="list">{''.join(items)}</div>
</section>"""

TOAST = f"""<div class="toast" style="position:absolute;right:24px;bottom:24px">{ic("check","sm")}
<span>Password disalin. Clipboard dibersihkan dalam <b>24 dtk</b></span>{ring(0.8)}</div>"""

# ---------------- 01 setup: master password ----------------
page("01-setup-master-password", f"""
<div class="auth">
  <div class="stepper">
    <div class="st on"><span class="n">1</span>Master password</div><div class="line"></div>
    <div class="st"><span class="n">2</span>Recovery Key</div><div class="line"></div>
    <div class="st"><span class="n">3</span>Selesai</div>
  </div>
  <div class="card card-pad" style="display:flex;flex-direction:column;gap:20px">
    <div style="display:flex;flex-direction:column;gap:6px">
      <div class="logo" style="width:40px;height:40px;border-radius:11px;margin-bottom:10px">{ic("shield","lg")}</div>
      <h1>Buat master password</h1>
      <p class="muted">Satu-satunya password yang perlu Anda ingat. Tidak pernah dikirim ke server.</p>
    </div>
    <div class="field"><label>Master password</label>
      <div class="input lg focus"><span class="val pw" style="font-size:15px">kopi-Hujan-Jendela-Merbabu-73</span><span class="btn-icon active">{ic("eye-off","sm")}</span></div>
      <div class="strength" data-score="4"><div class="bars"><i></i><i></i><i></i><i></i></div>
        <div class="meta"><span style="color:var(--zp-accent);font-weight:600">Sangat kuat</span><span class="subtle">Perkiraan waktu tebak: berabad-abad</span></div></div>
    </div>
    <div class="field"><label>Ulangi master password</label>
      <div class="input lg"><span class="val dots">•••••••••••••••••••••<//span>{ic("check","sm")}</div>
    </div>
    <div class="field"><label>Petunjuk (opsional)</label>
      <div class="input"><span class="ph">Jangan tulis password-nya di sini</span></div>
      <span class="hint">Petunjuk disimpan tanpa enkripsi dan terlihat di layar unlock.</span>
    </div>
    <div class="banner warning">{ic("alert")}<div><b>Tidak ada reset password.</b> Jika master password lupa dan Recovery Key hilang, vault tidak bisa dibuka oleh siapa pun, termasuk Anda.</div></div>
    <div class="btn btn-primary lg block">Lanjut ke Recovery Key {ic("chev-right","sm")}</div>
  </div>
  <div class="auth-foot">{ic("lock","sm")}Dienkripsi di browser · Argon2id + XChaCha20-Poly1305</div>
</div>""")

# ---------------- 02 setup: recovery key ----------------
groups = ["7Q4M", "2XKD", "R9WF", "HP3T", "B6NZ", "Y8CJ", "4LVS", "QE2A"]
keyhtml = "".join(f'<div style="background:var(--zp-surface-2);border:1px solid var(--zp-border);border-radius:8px;padding:10px 0;text-align:center" class="mono"><span class="subtle" style="font-size:10px;display:block;line-height:12px">{i+1}</span><span style="font-size:17px;font-weight:600;letter-spacing:.08em">{pw(g)}</span></div>' for i, g in enumerate(groups))
page("02-setup-recovery-key", f"""
<div class="auth">
  <div class="stepper">
    <div class="st done"><span class="n">{ic("check","sm")}</span>Master password</div><div class="line"></div>
    <div class="st on"><span class="n">2</span>Recovery Key</div><div class="line"></div>
    <div class="st"><span class="n">3</span>Selesai</div>
  </div>
  <div class="card card-pad" style="display:flex;flex-direction:column;gap:20px;width:520px">
    <div style="display:flex;flex-direction:column;gap:6px">
      <h1>Simpan Recovery Key Anda</h1>
      <p class="muted">Kunci cadangan untuk membuka vault jika master password lupa. <b style="color:var(--zp-text)">Hanya ditampilkan sekali.</b></p>
    </div>
    <div style="display:grid;grid-template-columns:repeat(4,1fr);gap:8px">{keyhtml}</div>
    <div style="display:flex;gap:8px">
      <div class="btn btn-secondary sm">{ic("copy","sm")}Salin</div>
      <div class="btn btn-secondary sm">{ic("download","sm")}Unduh .txt</div>
      <div class="btn btn-secondary sm">{ic("printer","sm")}Cetak</div>
    </div>
    <div class="banner info">{ic("info")}<div>Tulis di kertas atau simpan di tempat terpisah dari perangkat ini. Jangan simpan di dalam ZeroPass sendiri.</div></div>
    <div class="divider"></div>
    <div class="field"><label>Konfirmasi: ketik grup ke-6</label>
      <div class="input focus" style="width:160px"><span class="val mono" style="letter-spacing:.08em;font-weight:600">{pw("Y8C")}<span class="caret"></span></span></div>
    </div>
    <div class="checkbox"><span class="box on">{ic("check")}</span><span>Saya sudah menyimpan Recovery Key di tempat yang aman.</span></div>
    <div style="display:flex;gap:8px">
      <div class="btn btn-ghost lg">{ic("chev-left","sm")}Kembali</div>
      <div class="btn btn-primary lg disabled" style="flex:1">Buat vault</div>
    </div>
  </div>
</div>""")

# ---------------- 03 unlock ----------------
page("03-unlock", f"""
<div class="auth">
  <div class="card card-pad" style="display:flex;flex-direction:column;gap:22px;width:400px;align-items:stretch">
    <div style="display:flex;flex-direction:column;align-items:center;gap:12px;text-align:center;padding-top:8px">
      <div class="logo" style="width:56px;height:56px;border-radius:16px">{ic("lock","xl")}</div>
      <h1>Vault terkunci</h1>
      <p class="muted" style="font-size:13px">zeropass.tail8c2e.ts.net</p>
    </div>
    <div class="field"><label>Master password</label>
      <div class="input lg focus"><span class="val dots">••••••••••••<span class="caret"></span></span><span class="btn-icon">{ic("eye","sm")}</span></div>
      <span class="hint">Petunjuk: gunung + kopi</span>
    </div>
    <div class="btn btn-primary lg block">{ic("unlock","sm")}Buka vault <span class="kbd" style="margin-left:4px;border-color:rgba(0,0,0,.2);color:inherit;background:transparent">Enter</span></div>
    <div style="display:flex;justify-content:center"><a style="font-size:13px">Lupa master password? Pakai Recovery Key</a></div>
  </div>
  <div class="auth-foot">{ic("shield-check","sm")}Terhubung lewat Tailscale · v1.0.0</div>
</div>""")

# ---------------- 03b unlock error + TOTP ----------------
page("03b-unlock-error-2fa", f"""
<div class="auth" style="flex-direction:row;gap:32px">
  <div class="card card-pad" style="display:flex;flex-direction:column;gap:20px;width:400px">
    <div style="display:flex;flex-direction:column;align-items:center;gap:12px;text-align:center;padding-top:8px">
      <div class="logo" style="width:56px;height:56px;border-radius:16px;background:var(--zp-danger)">{ic("lock","xl")}</div>
      <h1>Vault terkunci</h1>
    </div>
    <div class="field"><label>Master password</label>
      <div class="input lg error"><span class="val dots">•••••••••</span><span class="btn-icon">{ic("eye","sm")}</span></div>
      <span class="hint error">Master password salah. 2 percobaan lagi sebelum jeda 60 detik.</span>
    </div>
    <div class="btn btn-primary lg block">{ic("unlock","sm")}Buka vault</div>
  </div>
  <div class="card card-pad" style="display:flex;flex-direction:column;gap:20px;width:400px">
    <div style="display:flex;flex-direction:column;align-items:center;gap:12px;text-align:center;padding-top:8px">
      <div class="logo" style="width:56px;height:56px;border-radius:16px">{ic("smartphone","xl")}</div>
      <h1>Verifikasi 2 langkah</h1>
      <p class="muted" style="font-size:13px">Masukkan kode 6 digit dari aplikasi authenticator.</p>
    </div>
    <div style="display:grid;grid-template-columns:repeat(6,1fr);gap:8px">
      {''.join(f'<div class="input lg {"focus" if i==4 else ""}" style="justify-content:center;padding:0;font:600 22px var(--zp-font-mono)">{d}</div>' for i,d in enumerate(["4","8","2","9",""," "]))}
    </div>
    <div class="btn btn-primary lg block">Verifikasi</div>
    <div class="checkbox" style="font-size:13px;justify-content:center"><span class="box"></span><span class="muted">Percayai perangkat ini 30 hari</span></div>
  </div>
</div>""")

# ---------------- 04 vault + detail ----------------
detail_view = f"""
<section class="detail" style="position:relative">
  <div class="detail-head">
    <div class="tile lg" style="background:#24292F">G</div>
    <div><h2>GitHub</h2><div class="muted" style="font-size:13px">Login · {ic("star","sm")} Favorit</div></div>
    <div class="actions"><div class="btn btn-secondary sm">{ic("edit","sm")}Edit</div><div class="btn-icon">{ic("more")}</div></div>
  </div>
  <div class="detail-body">
    <div class="fieldset">
      <div class="frow hover"><div class="grow"><div class="k">Username</div><div class="v">last.dev@gmail.com</div></div><div class="acts"><span class="btn-icon">{ic("copy","sm")}</span></div></div>
      <div class="frow"><div class="grow"><div class="k">Password</div><div class="v">{pw("Vx7#pQ!2mK9&wTz4@Lr8")}</div></div>
        <span class="badge accent">{ic("shield-check")}Kuat</span>
        <div class="acts"><span class="btn-icon active">{ic("eye-off","sm")}</span><span class="btn-icon">{ic("copy","sm")}</span></div></div>
      <div class="frow"><div class="grow"><div class="k">Kode verifikasi (TOTP)</div><div class="v mono" style="font-size:20px;font-weight:600;letter-spacing:.06em;color:var(--zp-accent)">482 913</div></div>
        <div style="display:flex;align-items:center;gap:6px" class="subtle">{ring(0.6, 20)}<span style="font-size:12px">18 dtk</span></div>
        <div class="acts"><span class="btn-icon">{ic("copy","sm")}</span></div></div>
    </div>
    <div class="fieldset">
      <div class="frow"><div class="grow"><div class="k">Website</div><div class="v">https://github.com/login</div></div><div class="acts"><span class="btn-icon">{ic("external","sm")}</span><span class="btn-icon">{ic("copy","sm")}</span></div></div>
    </div>
    <div class="fieldset">
      <div class="frow" style="align-items:flex-start"><div class="grow"><div class="k">Catatan</div><div class="v muted">Kode cadangan 2FA disimpan di Catatan aman "GitHub recovery codes".</div></div></div>
    </div>
    <div class="meta-line"><span>Dibuat 2 Des 2026</span><span>Diubah 3 hari lalu</span><span>Password diganti 14 Des 2026</span></div>
  </div>
  {TOAST}
</section>"""
page("04-vault-list-detail", f'<div class="app">{sidebar("all")}<main class="main">{list_col("GitHub")}{detail_view}</main></div>')

# ---------------- 04b search ----------------
page("04b-vault-search", f'<div class="app">{sidebar("all")}<main class="main">{list_col("Gmail", query="gmail")}{detail_view.replace(TOAST, "")}</main></div>')

# ---------------- 04c empty vault ----------------
empty = f"""
<section class="detail" style="align-items:center;justify-content:center;gap:16px;text-align:center">
  <div class="logo" style="width:64px;height:64px;border-radius:18px;background:var(--zp-accent-soft);color:var(--zp-accent)">{ic("shield-check","xl")}</div>
  <h2>Vault Anda siap</h2>
  <p class="muted" style="max-width:380px">Tambahkan login pertama, atau impor dari Bitwarden atau Chrome lewat file CSV.</p>
  <div style="display:flex;gap:8px;margin-top:8px"><div class="btn btn-primary">{ic("plus","sm")}Tambah login</div><div class="btn btn-secondary">{ic("upload","sm")}Impor CSV</div></div>
</section>"""
page("04c-vault-empty", f'<div class="app">{sidebar("all")}<main class="main">{empty}</main></div>')

# ---------------- 05 edit entry ----------------
edit_view = f"""
<section class="detail">
  <div class="detail-head">
    <div class="tile lg" style="background:#24292F">G</div>
    <div><h2>Edit login</h2><div class="muted" style="font-size:13px">Perubahan dienkripsi sebelum disimpan</div></div>
    <div class="actions"><div class="btn btn-ghost sm">Batal</div><div class="btn btn-primary sm">{ic("check","sm")}Simpan <span class="kbd" style="border-color:rgba(0,0,0,.2);color:inherit;background:transparent">Ctrl S</span></div></div>
  </div>
  <div class="detail-body" style="gap:16px">
    <div style="display:grid;grid-template-columns:1fr 160px;gap:12px">
      <div class="field"><label>Nama</label><div class="input"><span class="val">GitHub</span></div></div>
      <div class="field"><label>Tipe</label><div class="input select"><span class="val">Login</span>{ic("chev-down","sm")}</div></div>
    </div>
    <div class="field"><label>Username / email</label><div class="input"><span class="val">last.dev@gmail.com</span></div></div>
    <div class="field"><label>Password</label>
      <div style="display:flex;gap:8px">
        <div class="input focus" style="flex:1"><span class="val">{pw("Vx7#pQ!2mK9&wTz4@Lr8")}</span><span class="btn-icon active">{ic("eye-off","sm")}</span></div>
        <div class="btn btn-secondary">{ic("wand","sm")}Generate</div>
      </div>
      <div class="strength" data-score="4"><div class="bars"><i></i><i></i><i></i><i></i></div><div class="meta"><span style="color:var(--zp-accent)">Sangat kuat · 20 karakter</span><span class="subtle">Tidak dipakai di entri lain</span></div></div>
    </div>
    <div class="field"><label>Website</label>
      <div class="input"><span class="val">https://github.com/login</span></div>
      <a style="font-size:13px;display:flex;gap:6px;align-items:center">{ic("plus","sm")}Tambah URL lain</a>
    </div>
    <div class="field"><label>Kunci TOTP (2FA)</label>
      <div class="input"><span class="val mono subtle">JBSW Y3DP EHPK 3PXP ••••</span><span class="badge accent">{ic("check")}Valid</span></div>
      <span class="hint">Tempel secret atau URI otpauth://. Scan QR akan hadir setelah v1.0.</span>
    </div>
    <div class="field"><label>Catatan</label><div class="input textarea"><span class="val" style="white-space:normal">Kode cadangan 2FA disimpan di Catatan aman "GitHub recovery codes".</span></div></div>
    <div style="display:flex;align-items:center;justify-content:space-between;padding-top:4px">
      <div class="checkbox"><span class="box on">{ic("check")}</span><span>Favorit</span></div>
      <div class="btn btn-danger sm">{ic("trash","sm")}Pindahkan ke tempat sampah</div>
    </div>
  </div>
</section>"""
page("05-entry-edit", f'<div class="app">{sidebar("all")}<main class="main">{list_col("GitHub")}{edit_view}</main></div>')

# ---------------- 06 generator ----------------
gen = f"""
<section class="page">
  <div class="page-head"><div><h1>Generator</h1><p class="muted">Dibuat di browser dengan CSPRNG. Tidak ada riwayat yang disimpan.</p></div></div>
  <div class="page-body" style="max-width:720px">
    <div class="segmented"><span class="on">Password</span><span>Passphrase</span></div>
    <div class="card" style="padding:28px 24px;display:flex;flex-direction:column;gap:18px">
      <div style="font-size:26px;line-height:36px;word-break:break-all;text-align:center;padding:8px 0">{pw("h7$Rq2!vNx9@Lk4#Tz8mW^cB")}</div>
      <div class="strength" data-score="4"><div class="bars"><i></i><i></i><i></i><i></i></div><div class="meta"><span style="color:var(--zp-accent);font-weight:600">Sangat kuat</span><span class="subtle">≈ 155 bit entropi</span></div></div>
      <div style="display:flex;gap:8px;justify-content:center">
        <div class="btn btn-secondary">{ic("refresh","sm")}Buat ulang</div>
        <div class="btn btn-primary">{ic("copy","sm")}Salin</div>
        <div class="btn btn-ghost">{ic("plus","sm")}Pakai di entri baru</div>
      </div>
    </div>
    <div class="card">
      <div class="srow"><div class="grow"><div class="t">Panjang</div></div>
        <div class="slider" style="width:280px"><div class="track"></div><div class="fill" style="width:30%"></div><div class="thumb" style="left:30%"></div></div>
        <div class="input sm mono" style="width:64px;height:32px;justify-content:center">24</div></div>
      <div class="srow"><div class="grow"><div class="t">Huruf besar (A–Z)</div></div><div class="switch on"></div></div>
      <div class="srow"><div class="grow"><div class="t">Huruf kecil (a–z)</div></div><div class="switch on"></div></div>
      <div class="srow"><div class="grow"><div class="t">Angka (0–9)</div><div class="d">Minimal 2</div></div><div class="switch on"></div></div>
      <div class="srow"><div class="grow"><div class="t">Simbol (!@#$%^&amp;*)</div><div class="d">Minimal 2</div></div><div class="switch on"></div></div>
      <div class="srow"><div class="grow"><div class="t">Hindari karakter mirip</div><div class="d">Tanpa I, l, 1, O, 0</div></div><div class="switch"></div></div>
    </div>
  </div>
</section>"""
page("06-generator", f'<div class="app">{sidebar("gen")}<main class="main">{gen}</main></div>')

# ---------------- 06b passphrase in popover over edit ----------------
popover = f"""
<div style="position:absolute;top:342px;right:160px;width:400px" class="card">
  <div style="padding:16px;display:flex;flex-direction:column;gap:14px;box-shadow:var(--zp-shadow-3);border-radius:var(--zp-radius-lg)">
    <div style="display:flex;justify-content:space-between;align-items:center"><div class="segmented"><span>Password</span><span class="on">Passphrase</span></div><span class="btn-icon">{ic("x","sm")}</span></div>
    <div class="mono" style="font-size:17px;line-height:26px;background:var(--zp-surface-2);border:1px solid var(--zp-border);border-radius:10px;padding:12px 14px">{pw("kopi-Hujan-Jendela-Merbabu-Sore-73")}</div>
    <div class="strength" data-score="4"><div class="bars"><i></i><i></i><i></i><i></i></div><div class="meta"><span style="color:var(--zp-accent)">Sangat kuat</span><span class="subtle">6 kata · ≈ 79 bit</span></div></div>
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:10px">
      <div class="field"><label>Jumlah kata</label><div class="input sm" style="height:34px"><span class="val">6</span>{ic("chev-down","sm")}</div></div>
      <div class="field"><label>Pemisah</label><div class="input sm" style="height:34px"><span class="val mono">-</span>{ic("chev-down","sm")}</div></div>
    </div>
    <div style="display:flex;gap:16px"><div class="checkbox" style="font-size:13px"><span class="box on">{ic("check")}</span>Kapital</div><div class="checkbox" style="font-size:13px"><span class="box on">{ic("check")}</span>Tambah angka</div></div>
    <div style="display:flex;gap:8px"><div class="btn btn-secondary sm">{ic("refresh","sm")}</div><div class="btn btn-primary sm" style="flex:1">Pakai passphrase ini</div></div>
  </div>
</div>"""
page("06b-generator-popover", f'<div class="app" style="position:relative">{sidebar("all")}<main class="main">{list_col("GitHub")}{edit_view}</main>{popover}</div>')

# ---------------- 07 settings + update banner ----------------
settings = f"""
<section class="page">
  <div class="page-head"><h1>Pengaturan</h1></div>
  <div class="page-body">
    <div class="banner accent" style="align-items:center;padding:14px 16px">{ic("sparkle")}
      <div style="flex:1"><b>Update tersedia: v1.0.1</b> <span class="badge accent" style="margin-left:6px">{ic("shield-check")}Tanda tangan valid</span><div class="muted" style="margin-top:2px">Perbaikan keamanan dan bug · dirilis 16 Des 2026 · 9,4 MB</div></div>
      <div class="btn btn-ghost sm">Catatan rilis</div>
      <div class="btn btn-primary sm">{ic("download","sm")}Update sekarang</div>
    </div>

    <div class="section"><h4>Keamanan</h4><div class="card">
      <div class="srow">{ic("key")}<div class="grow"><div class="t">Master password</div><div class="d">Terakhir diganti 2 Des 2026</div></div><div class="btn btn-secondary sm">Ganti</div></div>
      <div class="srow">{ic("smartphone")}<div class="grow"><div class="t">Verifikasi 2 langkah (TOTP)</div><div class="d">Minta kode authenticator saat unlock</div></div><span class="badge accent">Aktif</span><div class="btn btn-ghost sm">Kelola</div></div>
      <div class="srow">{ic("shield")}<div class="grow"><div class="t">Recovery Key</div><div class="d">Membuat yang baru akan membatalkan Recovery Key lama</div></div><div class="btn btn-secondary sm">Buat baru</div></div>
      <div class="srow">{ic("user")}<div class="grow"><div class="t">Sesi aktif</div><div class="d">2 perangkat · laptop (ini), Pixel 8</div></div><div class="btn btn-ghost sm">Lihat</div></div>
    </div></div>

    <div class="section"><h4>Auto-lock &amp; clipboard</h4><div class="card">
      <div class="srow"><div class="grow"><div class="t">Kunci otomatis saat tidak aktif</div></div><div class="input select" style="width:160px;height:34px"><span class="val">5 menit</span>{ic("chev-down","sm")}</div></div>
      <div class="srow"><div class="grow"><div class="t">Kunci saat tab disembunyikan</div><div class="d">Setelah 1 menit di latar belakang</div></div><div class="switch on"></div></div>
      <div class="srow"><div class="grow"><div class="t">Bersihkan clipboard</div></div><div class="input select" style="width:160px;height:34px"><span class="val">30 detik</span>{ic("chev-down","sm")}</div></div>
    </div></div>

    <div class="section"><h4>Tampilan</h4><div class="card">
      <div class="srow"><div class="grow"><div class="t">Tema</div></div><div class="segmented"><span>Terang</span><span class="on">Gelap</span><span>Sistem</span></div></div>
    </div></div>

    <div class="section"><h4>Tentang</h4><div class="card">
      <div class="srow">{ic("server")}<div class="grow"><div class="t">ZeroPass v1.0.0</div><div class="d">Optiplex · zeropass.tail8c2e.ts.net · cek update terakhir 10 menit lalu</div></div><div class="btn btn-ghost sm">{ic("refresh","sm")}Cek sekarang</div></div>
    </div></div>
  </div>
</section>"""
page("07-settings-update-banner", f'<div class="app">{sidebar("settings")}<main class="main">{settings}</main></div>')

# ---------------- 08 update confirm modal ----------------
checks = [("Tanda tangan Ed25519 + ML-DSA-65 cocok", True), ("Versi lebih baru dari v1.0.0", True), ("Backup database dibuat sebelum mengganti program", None)]
checkrows = "".join(
    f'<div style="display:flex;gap:10px;align-items:center;font-size:13px">'
    f'<span style="width:20px;height:20px;border-radius:50%;display:flex;align-items:center;justify-content:center;background:{"var(--zp-accent-soft)" if ok else "var(--zp-surface-3)"};color:{"var(--zp-accent)" if ok else "var(--zp-text-subtle)"}">{ic("check" if ok else "clock","sm")}</span>{t}</div>'
    for t, ok in checks)
modal = f"""
<div class="backdrop"><div class="modal">
  <div class="modal-head"><div class="logo" style="width:40px;height:40px;border-radius:11px">{ic("download","lg")}</div>
    <div style="flex:1"><h2>Pasang update v1.0.1</h2><p class="muted" style="font-size:13px">Dari v1.0.0 · 9,4 MB</p></div><span class="btn-icon">{ic("x","sm")}</span></div>
  <div class="modal-body">
    <div style="display:flex;flex-direction:column;gap:10px;background:var(--zp-surface-2);border:1px solid var(--zp-border);border-radius:10px;padding:14px">{checkrows}</div>
    <div style="font-size:13px" class="muted"><b style="color:var(--zp-text)">Yang berubah:</b> memperbaiki timeout sesi di Safari iOS; memperbarui dependensi <span class="mono">axum</span> (perbaikan keamanan).</div>
    <div class="banner info">{ic("info")}<div>ZeroPass akan offline sekitar 30 detik. Jika versi baru gagal start, versi lama dipulihkan otomatis.</div></div>
    <div class="field"><label>Konfirmasi dengan master password</label>
      <div class="input lg focus"><span class="val dots">••••••••••••••<span class="caret"></span></span><span class="btn-icon">{ic("eye","sm")}</span></div></div>
  </div>
  <div class="modal-foot"><div class="btn btn-ghost">Batal</div><div class="btn btn-primary">{ic("refresh","sm")}Update &amp; restart</div></div>
</div></div>"""
page("08-update-confirm", f'<div class="app">{sidebar("settings")}<main class="main">{settings}</main></div>{modal}')

# ---------------- 08b update progress ----------------
steps = [("Mengunduh dan memverifikasi rilis", "done"), ("Membuat backup database", "done"), ("Mengganti program dan restart", "now"), ("Health check versi baru", "todo")]
def st_icon(s):
    if s == "done": return f'<span style="width:22px;height:22px;border-radius:50%;background:var(--zp-accent);color:var(--zp-text-inverse);display:flex;align-items:center;justify-content:center">{ic("check","sm")}</span>'
    if s == "now": return f'<span style="width:22px;height:22px;display:flex">{ring(0.35,22)}</span>'
    return '<span style="width:22px;height:22px;border-radius:50%;border:1.5px solid var(--zp-border-strong)"></span>'
steprows = "".join(f'<div style="display:flex;gap:12px;align-items:center;{"color:var(--zp-text-subtle)" if s=="todo" else ""}">{st_icon(s)}<span style="{"font-weight:600" if s=="now" else ""}">{t}</span></div>' for t, s in steps)
page("08b-update-progress", f"""
<div class="auth">
  <div class="card card-pad" style="width:440px;display:flex;flex-direction:column;gap:20px">
    <div><h2>Memperbarui ke v1.0.1</h2><p class="muted" style="font-size:13px">Jangan tutup tab ini. Halaman akan memuat ulang sendiri.</p></div>
    <div style="display:flex;flex-direction:column;gap:14px">{steprows}</div>
    <div class="slider"><div class="track"></div><div class="fill" style="width:62%"></div></div>
    <p class="hint">Vault akan terkunci setelah update. Buka dengan master password seperti biasa.</p>
  </div>
</div>""")

# ---------------- 09 backups ----------------
brow = [("17 Des 2026, 02:00", "Otomatis", "412 KB", "ok"), ("16 Des 2026, 21:47", "Sebelum update v1.0.0", "409 KB", "ok"), ("16 Des 2026, 02:00", "Otomatis", "409 KB", "ok"), ("15 Des 2026, 02:00", "Otomatis", "401 KB", "ok")]
rows = "".join(f'<tr><td>{d}</td><td class="muted">{k}</td><td class="mono muted">{s}</td><td><span class="badge accent">{ic("check")}Terverifikasi</span></td></tr>' for d, k, s, _ in brow)
backup = f"""
<section class="page">
  <div class="page-head"><div><h1>Backup &amp; ekspor</h1><p class="muted">Backup server berisi data terenkripsi saja.</p></div></div>
  <div class="page-body">
    <div class="section"><h4>Backup otomatis di Optiplex</h4><div class="card">
      <div class="srow">{ic("archive")}<div class="grow"><div class="t">Setiap hari pukul 02:00 · disimpan 30 hari</div><div class="d">Terakhir: hari ini 02:00 · 30 backup · total 12,1 MB · <span class="mono">C:\\ZeroPass\\backups</span></div></div><div class="btn btn-secondary sm">{ic("plus","sm")}Backup sekarang</div></div>
      <table class="table"><thead><tr><th>Waktu</th><th>Jenis</th><th>Ukuran</th><th>Status</th></tr></thead><tbody>{rows}</tbody></table>
      <div class="srow" style="border-top:1px solid var(--zp-border)">{ic("info","sm")}<div class="grow d" style="margin:0">Pemulihan dilakukan di Optiplex dengan <span class="mono">restore.ps1</span>, supaya tidak bisa dipicu dari browser.</div><a style="font-size:13px">Panduan restore</a></div>
    </div></div>

    <div class="section"><h4>Ekspor</h4><div class="card">
      <div class="srow">{ic("shield-check")}<div class="grow"><div class="t">Ekspor terenkripsi (.zpx)</div><div class="d">Dilindungi password ekspor terpisah. Disarankan untuk cadangan offline.</div></div><div class="btn btn-primary sm">{ic("download","sm")}Ekspor .zpx</div></div>
      <div class="srow">{ic("alert")}<div class="grow"><div class="t">Ekspor CSV (tidak terenkripsi)</div><div class="d">Semua password terbaca siapa pun yang memegang file. Hapus setelah dipakai.</div></div><div class="btn btn-danger sm">Ekspor CSV…</div></div>
    </div></div>

    <div class="section"><h4>Impor</h4>
      <div class="dropzone">{ic("upload","lg")}<div class="grow" style="flex:1"><div style="font-weight:500">Tarik file CSV atau .zpx ke sini</div><div class="hint">Didukung: Bitwarden CSV, Chrome CSV, ZeroPass .zpx. File dibaca di browser, tidak diunggah mentah.</div></div><div class="btn btn-secondary sm">Pilih file</div></div>
    </div>
  </div>
</section>"""
page("09-backups", f'<div class="app">{sidebar("backup")}<main class="main">{backup}</main></div>')

# ---------------- 10 mobile ----------------
MOB_CSS = """
.m { width:390px; height:844px; display:flex; flex-direction:column; background:var(--zp-bg); position:relative; overflow:hidden }
.m-top { padding:52px 16px 12px; display:flex; flex-direction:column; gap:12px; border-bottom:1px solid var(--zp-border) }
.m-bar { display:flex; align-items:center; justify-content:space-between }
.m-tabs { margin-top:auto; display:grid; grid-template-columns:repeat(4,1fr); border-top:1px solid var(--zp-border); background:var(--zp-surface-1); padding:8px 0 28px }
.m-tabs div { display:flex; flex-direction:column; align-items:center; gap:4px; font-size:11px; color:var(--zp-text-subtle) }
.m-tabs .on { color:var(--zp-accent) }
.fab { position:absolute; right:20px; bottom:104px; width:56px; height:56px; border-radius:18px; background:var(--zp-accent); color:var(--zp-text-inverse); display:flex; align-items:center; justify-content:center; box-shadow:var(--zp-shadow-2) }
.m .item { padding:10px 8px }
"""
tabs = f"""<div class="m-tabs"><div class="on">{ic("grid")}Vault</div><div>{ic("wand")}Generator</div><div>{ic("settings")}Pengaturan</div><div>{ic("lock")}Kunci</div></div>"""
mlist = "".join(f'<div class="item"><div class="tile" style="background:{c}">{l}</div><div class="txt"><div class="t">{t}</div><div class="s">{s}</div></div>{ic("chev-right","sm subtle")}</div>' for t, s, c, l, _ in ENTRIES)
page("10a-mobile-vault", f"""<div class="m">
<div class="m-top"><div class="m-bar"><h1>Vault</h1><span class="badge">{ic("clock")}4:12</span></div>
<div class="input">{ic("search")}<span class="ph">Cari di vault…</span></div>
<div style="display:flex;gap:6px"><span class="badge accent">Semua 42</span><span class="badge">Favorit 6</span><span class="badge">Login 37</span><span class="badge">Catatan 5</span></div></div>
<div class="list" style="padding:8px">{mlist}</div>
<div class="fab">{ic("plus","lg")}</div>{tabs}</div>""", extra_css=MOB_CSS)

page("10b-mobile-entry", f"""<div class="m">
<div class="m-top" style="border:0"><div class="m-bar"><span class="btn-icon">{ic("chev-left")}</span><div class="btn btn-ghost sm">{ic("edit","sm")}Edit</div></div>
<div style="display:flex;gap:14px;align-items:center"><div class="tile lg" style="background:#24292F">G</div><div><h2>GitHub</h2><div class="muted" style="font-size:13px">Login</div></div></div></div>
<div style="padding:4px 16px;display:flex;flex-direction:column;gap:14px">
 <div class="fieldset">
  <div class="frow"><div class="grow"><div class="k">Username</div><div class="v">last.dev@gmail.com</div></div><span class="btn-icon">{ic("copy","sm")}</span></div>
  <div class="frow"><div class="grow"><div class="k">Password</div><div class="v dots">••••••••••••••</div></div><span class="btn-icon">{ic("eye","sm")}</span><span class="btn-icon">{ic("copy","sm")}</span></div>
  <div class="frow"><div class="grow"><div class="k">Kode verifikasi</div><div class="v mono" style="font-size:20px;font-weight:600;color:var(--zp-accent);letter-spacing:.06em">482 913</div></div>{ring(0.6,20)}<span class="btn-icon">{ic("copy","sm")}</span></div>
 </div>
 <div class="fieldset"><div class="frow"><div class="grow"><div class="k">Website</div><div class="v">github.com/login</div></div><span class="btn-icon">{ic("external","sm")}</span></div></div>
 <div class="btn btn-primary lg block">{ic("copy","sm")}Salin password</div>
</div>
<div class="toast" style="position:absolute;left:16px;right:16px;bottom:104px">{ic("check","sm")}<span style="flex:1">Username disalin · dibersihkan 28 dtk</span>{ring(0.93)}</div>
{tabs}</div>""", extra_css=MOB_CSS)

# ---------------- 00 design system sheet ----------------
def sw(var, label):
    return f'<div style="display:flex;flex-direction:column;gap:6px"><div style="height:56px;border-radius:10px;background:var({var});border:1px solid var(--zp-border)"></div><div style="font-size:12px;font-weight:500">{label}</div><div class="mono subtle" style="font-size:11px">{var}</div></div>'
swatch_groups = [
    ("Permukaan", [("--zp-bg","bg"),("--zp-surface-1","surface-1"),("--zp-surface-2","surface-2"),("--zp-surface-3","surface-3"),("--zp-border","border"),("--zp-border-strong","border-strong")]),
    ("Teks & aksen", [("--zp-text","text"),("--zp-text-muted","text-muted"),("--zp-text-subtle","text-subtle"),("--zp-accent","accent"),("--zp-accent-hover","accent-hover"),("--zp-accent-soft","accent-soft")]),
    ("Status", [("--zp-danger","danger"),("--zp-warning","warning"),("--zp-info","info"),("--zp-success","success"),("--zp-pw-digit","pw-digit"),("--zp-pw-symbol","pw-symbol")]),
]
swhtml = "".join(f'<div class="section"><h4>{g}</h4><div style="display:grid;grid-template-columns:repeat(6,1fr);gap:14px">{"".join(sw(v,l) for v,l in items)}</div></div>' for g, items in swatch_groups)
type_rows = "".join(f'<div style="display:flex;align-items:baseline;gap:24px;padding:8px 0;border-bottom:1px solid var(--zp-border)"><span class="mono subtle" style="width:130px;font-size:11px">{n} · {s}/{lh}</span><span style="font-size:{s}px;line-height:{lh}px;font-weight:{w}">{t}</span></div>'
    for n, s, lh, w, t in [("3xl", 32, 40, 600, "Vault terkunci"), ("2xl · h1", 24, 32, 600, "Buat master password"), ("xl · h2", 20, 28, 600, "GitHub"), ("lg · h3", 16, 24, 600, "Semua item"), ("md · body", 14, 22, 400, "Satu-satunya password yang perlu Anda ingat."), ("sm", 13, 20, 400, "Terakhir diganti 2 Des 2026"), ("xs · label", 12, 16, 500, "KODE VERIFIKASI")])
ds = f"""
<div style="padding:48px 56px;display:flex;flex-direction:column;gap:40px;width:1280px">
  <div style="display:flex;align-items:center;gap:14px"><div class="logo" style="width:44px;height:44px;border-radius:12px">{ic("shield","lg")}</div>
    <div><h1>ZeroPass Design System</h1><p class="muted">v1.0 · token, tipografi, dan komponen · tema gelap (default)</p></div></div>
  {swhtml}
  <div style="display:grid;grid-template-columns:1.2fr 1fr;gap:40px">
    <div class="section"><h4>Tipografi · Inter / JetBrains Mono</h4>{type_rows}
      <div style="padding:12px 0;display:flex;gap:24px;align-items:baseline"><span class="mono subtle" style="width:130px;font-size:11px">mono · password</span><span style="font-size:18px">{pw("Vx7#pQ!2mK9&wTz4@Lr8")}</span></div></div>
    <div class="section"><h4>Spasi (basis 4px) & radius</h4>
      <div style="display:flex;flex-direction:column;gap:8px">{"".join(f'<div style="display:flex;align-items:center;gap:12px"><span class="mono subtle" style="width:70px;font-size:11px">space-{k}</span><div style="height:12px;width:{v}px;background:var(--zp-accent);border-radius:2px"></div><span class="mono subtle" style="font-size:11px">{v}px</span></div>' for k,v in [(1,4),(2,8),(3,12),(4,16),(6,24),(8,32),(12,48),(16,64)])}</div>
      <div style="display:flex;gap:16px;margin-top:12px">{"".join(f'<div style="text-align:center"><div style="width:64px;height:64px;background:var(--zp-surface-3);border:1px solid var(--zp-border-strong);border-radius:{r}px"></div><div class="mono subtle" style="font-size:11px;margin-top:6px">{n} {r}</div></div>' for n,r in [("sm",6),("md",10),("lg",14)])}</div>
    </div>
  </div>

  <div class="section"><h4>Tombol</h4>
    <div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap">
      <div class="btn btn-primary">{ic("unlock","sm")}Primary</div><div class="btn btn-primary hover">Hover</div><div class="btn btn-primary focus">Focus</div><div class="btn btn-primary disabled">Disabled</div>
      <div class="btn btn-secondary">Secondary</div><div class="btn btn-ghost">Ghost</div><div class="btn btn-danger">{ic("trash","sm")}Danger</div><div class="btn btn-danger-solid">Hapus permanen</div>
    </div>
    <div style="display:flex;gap:12px;align-items:center">
      <div class="btn btn-primary sm">Small 32</div><div class="btn btn-primary">Default 40</div><div class="btn btn-primary lg">Large 48</div>
      <span class="btn-icon">{ic("copy","sm")}</span><span class="btn-icon hover">{ic("eye","sm")}</span><span class="btn-icon active">{ic("eye-off","sm")}</span>
    </div>
  </div>

  <div style="display:grid;grid-template-columns:1fr 1fr 1fr;gap:24px">
    <div class="field"><label>Input · default</label><div class="input"><span class="ph">Cari di vault…</span></div></div>
    <div class="field"><label>Input · focus</label><div class="input focus"><span class="val">last.dev@gmail.com<span class="caret"></span></span></div></div>
    <div class="field"><label>Input · error</label><div class="input error"><span class="val dots">•••••••</span></div><span class="hint error">Master password salah.</span></div>
    <div class="field"><label>Password + aksi</label><div class="input"><span class="val">{pw("h7$Rq2!vNx9@")}</span><span class="btn-icon">{ic("eye-off","sm")}</span><span class="btn-icon">{ic("copy","sm")}</span></div></div>
    <div class="field"><label>Select</label><div class="input select"><span class="val">5 menit</span>{ic("chev-down","sm")}</div></div>
    <div class="field"><label>Kontrol</label><div style="display:flex;gap:16px;align-items:center;height:40px"><div class="switch on"></div><div class="switch"></div><div class="checkbox"><span class="box on">{ic("check")}</span></div><div class="checkbox"><span class="box"></span></div><div class="segmented"><span class="on">Password</span><span>Passphrase</span></div></div></div>
  </div>

  <div style="display:grid;grid-template-columns:1fr 1fr;gap:24px">
    <div class="section"><h4>Pengukur kekuatan (skor zxcvbn 0–4)</h4>
      {"".join(f'<div class="strength" data-score="{s}"><div class="bars"><i></i><i></i><i></i><i></i></div><div class="meta"><span style="color:{c}">{t}</span><span class="subtle">{h}</span></div></div>' for s,c,t,h in [(1,"var(--zp-danger)","Lemah · ditolak untuk master password","skor 0–1"),(2,"var(--zp-warning)","Cukup","skor 2"),(3,"var(--zp-info)","Kuat","skor 3"),(4,"var(--zp-accent)","Sangat kuat","skor 4")])}
    </div>
    <div class="section"><h4>Badge & toast</h4>
      <div style="display:flex;gap:8px;flex-wrap:wrap"><span class="badge">Netral</span><span class="badge accent">{ic("shield-check")}Kuat</span><span class="badge warning">{ic("alert")}Dipakai ulang</span><span class="badge danger">{ic("alert")}Lemah</span><span class="badge info">{ic("info")}Baru</span></div>
      <div class="toast" style="width:fit-content">{ic("check","sm")}<span>Password disalin. Clipboard dibersihkan dalam <b>24 dtk</b></span>{ring(0.8)}</div>
    </div>
  </div>

  <div class="section"><h4>Banner</h4>
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:12px">
      <div class="banner accent">{ic("sparkle")}<div><b>Update tersedia: v1.0.1.</b> Tanda tangan valid.</div></div>
      <div class="banner info">{ic("info")}<div>ZeroPass akan offline sekitar 30 detik.</div></div>
      <div class="banner warning">{ic("alert")}<div><b>Tidak ada reset password.</b> Simpan Recovery Key.</div></div>
      <div class="banner danger">{ic("alert")}<div><b>Update gagal.</b> Versi lama sudah dipulihkan.</div></div>
    </div>
  </div>

  <div style="display:grid;grid-template-columns:360px 1fr;gap:24px">
    <div class="section"><h4>List item</h4><div class="card" style="padding:8px">
      <div class="item on"><div class="tile" style="background:#24292F">G</div><div class="txt"><div class="t">GitHub · selected</div><div class="s">last.dev@gmail.com</div></div>{ic("star","sm star")}</div>
      <div class="item hover"><div class="tile" style="background:#D93025">M</div><div class="txt"><div class="t">Gmail · hover</div><div class="s">last.dev@gmail.com</div></div></div>
      <div class="item"><div class="tile note">{ic("note","sm")}</div><div class="txt"><div class="t">Wi-Fi tamu · catatan</div><div class="s">Catatan aman</div></div></div>
    </div></div>
    <div class="section"><h4>Field baris (tampilan entri)</h4><div class="fieldset">
      <div class="frow"><div class="grow"><div class="k">Password</div><div class="v">{pw("Vx7#pQ!2mK9&wTz4@Lr8")}</div></div><span class="badge accent">{ic("shield-check")}Kuat</span><div class="acts"><span class="btn-icon">{ic("eye-off","sm")}</span><span class="btn-icon">{ic("copy","sm")}</span></div></div>
      <div class="frow"><div class="grow"><div class="k">Kode verifikasi (TOTP)</div><div class="v mono" style="font-size:20px;font-weight:600;color:var(--zp-accent);letter-spacing:.06em">482 913</div></div>{ring(0.6,20)}<div class="acts"><span class="btn-icon">{ic("copy","sm")}</span></div></div>
    </div></div>
  </div>

  <div class="section"><h4>Ikon (gaya Lucide, stroke 1.75, 16/18/22 px)</h4>
    <div style="display:flex;flex-wrap:wrap;gap:18px;color:var(--zp-text-muted)">{"".join(f'<div style="display:flex;flex-direction:column;align-items:center;gap:6px;width:64px">{ic(k,"lg")}<span class="mono subtle" style="font-size:10px">{k}</span></div>' for k in ICONS)}</div>
  </div>

  <div class="section"><h4>Tema terang (token yang sama)</h4>
    <div data-theme="light" style="background:var(--zp-bg);border-radius:14px;padding:24px;display:flex;gap:16px;align-items:center;color:var(--zp-text)">
      <div class="btn btn-primary">{ic("unlock","sm")}Buka vault</div><div class="btn btn-secondary">Secondary</div>
      <div class="input" style="width:240px"><span class="val">{pw("h7$Rq2!vNx9@")}</span></div>
      <span class="badge accent">{ic("shield-check")}Kuat</span><div class="switch on"></div>
      <div class="item on" style="width:260px;background:var(--zp-surface-1)"><div class="tile" style="background:#24292F">G</div><div class="txt"><div class="t">GitHub</div><div class="s">last.dev@gmail.com</div></div></div>
    </div>
  </div>
</div>"""
page("00-design-system", ds)

# light-mode vault for reference
page("04d-vault-light", f'<div class="app">{sidebar("all")}<main class="main">{list_col("GitHub")}{detail_view.replace(TOAST,"")}</main></div>', theme="light")

print("ok", sorted(p.name for p in OUT.glob("*.html")))
