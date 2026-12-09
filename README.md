# rTerm

Terminal emulator za Linux (Wayland + X11), pisan u Rustu sa Slint UI-jem.

## Instalacija (Arch)

```sh
cd packaging/arch
makepkg -si
```

Instalira `/usr/bin/rterm`, `.desktop` fajl i ikonicu, pa se rTerm pojavljuje u meniju.
Za razvoj je dovoljno `cargo run --release` iz korena projekta.

Na Archu su potrebni `rust`, `fontconfig` i (preporuka) `ttf-jetbrains-mono`.
Ako JetBrains Mono nije instaliran, rTerm uzima sistemski `monospace` font.

## Podešavanja

Otvaraš ih sa **Ctrl+Shift+P** ili dugmetom ⚙ u traci sa tabovima. Svaka izmena se
odmah vidi u terminalu. „Sačuvaj“ upisuje u config, a „Otkaži“ (ili Esc) vraća kako je bilo.

Isto se može menjati i direktno u **`~/.config/rterm/rterm.toml`** (pravi se pri prvom
pokretanju). Izmene fajla se primenjuju same od sebe, bez restarta. Ako fajl ima grešku,
rTerm je prikaže na dnu prozora i zadrži prethodna podešavanja.

```toml
theme = "Catppuccin Mocha"

[font]
family = ""        # prazno = JetBrains Mono ako postoji, inače sistemski monospace
size = 14.0

[cursor]
shape = "block"    # "block", "beam" ili "underline"
blink = true

[terminal]
scrollback = 10000
shell = ""         # prazno = $SHELL; može i "fish" ili "bash --login"

[mouse]
right_click = "copy-paste"  # kao Windows Terminal; ili "paste" (uvek nalepi), "none"

[window]
tab_bar = "always" # ili "auto" = sakrij kad je samo jedan tab
confirm_close = true
padding = 6.0
```

### Teme

Ugrađene: Catppuccin Mocha, Catppuccin Latte, Dracula, Gruvbox Dark, Nord, Tokyo Night,
Solarized Dark, One Dark. Boje trake sa tabovima i Podešavanja se izvode iz teme.

Svoju temu napravi kao `~/.config/rterm/themes/<ime>.toml` — primer je u
`moja-tema.toml.example` u istom folderu. Tema sa istim imenom kao ugrađena je zamenjuje.
I izmene tema se primenjuju odmah.

## Dropdown (kao Yakuake / Guake)

```sh
rterm --dropdown
```

Prvi poziv pokreće terminal bez okvira na vrhu ekrana. Svaki sledeći poziv ga sakrije
ili pokaže — sesije, tabovi i paneli ostaju živi dok je sakriven. Zato se ta komanda veže
na prečicu. Veličina (u % ekrana) se podešava u Podešavanjima ili u `rterm.toml`:

```toml
[dropdown]
width = 100
height = 45
```

### labwc

U `~/.config/labwc/rc.xml` (pa `labwc --reconfigure`):

```xml
<keyboard>
  <keybind key="F12">
    <action name="Execute" command="rterm --dropdown" />
  </keybind>
</keyboard>

<windowRules>
  <!-- Dropdown ima app_id "rterm-dropdown" -->
  <windowRule identifier="rterm-dropdown" serverDecoration="no"
              skipTaskbar="yes" skipWindowSwitcher="yes">
    <action name="MoveTo" x="0" y="0" />
  </windowRule>
</windowRules>
```

Na Waylandu program ne sme sam da bira gde mu je prozor — to radi kompozitor, zato je
potreban `MoveTo` u pravilu. Ako širina nije 100%, upiši `x` tako da bude na sredini
(npr. za 80% na ekranu od 1920 px: `x="192"`). Na X11 rTerm sam postavi i položaj.
Običan rTerm ima app_id `rterm`.

## Linkovi

Drži **Ctrl** i pređi mišem preko linka — podvuče se, a kursor postane ruka.
**Ctrl+klik** ga otvara u podrazumevanom programu (`xdg-open`).

- Prepoznaju se adrese u tekstu: `https://`, `http://`, `ftp://`, `file://`, `mailto:`,
  `ssh://`, `git://`, `gemini://`. Interpunkcija na kraju („…/strana).“) se odseca.
- Rade i OSC 8 linkovi koje programi sami označe (npr. `ls --hyperlink=auto`, gcc, systemd).
- Iz bezbednosnih razloga otvaraju se samo navedene šeme.

## Pretraga

Ctrl+Shift+F otvara traku u uglu aktivnog panela. Traži se kroz ceo ekran i istoriju;
svi vidljivi pogoci su istaknuti, a trenutni jače. Brojač pokazuje „trenutni/ukupno“.

- **Aa** — razlikuj velika i mala slova. Kad je isključeno, važi „pametno“ pravilo:
  upit sa velikim slovom se ipak traži tačno.
- **.\*** — upit je regularni izraz (npr. `err(or)?\b`), inače običan tekst.

## Prečice

| Akcija | Kako |
|---|---|
| Kopiraj / nalepi | Ctrl+Shift+C / Ctrl+Shift+V |
| Primary selekcija | označi mišem, nalepi srednjim klikom |
| Desni klik (kao Windows Terminal) | ako je nešto označeno — kopira; inače nalepi |
| Selekcija reči / linije | dupli / trostruki klik |
| Skrol kroz istoriju | točkić (Shift = brže), Shift+PgUp/PgDn, Shift+Home/End, ili scrollbar desno: uhvati i vuci, klik na traku skače na to mesto |
| Selekcija u htop/mc/vim | drži Shift dok označavaš |
| Novi tab (u istom folderu) | Ctrl+Shift+T, dugme +, dupli klik na prazan deo trake |
| Zatvori panel (poslednji panel zatvara tab) | Ctrl+Shift+W |
| Zatvori ceo tab | × ili srednji klik na tab |
| Podeli: novi panel desno / dole | Ctrl+Shift+E / Ctrl+Shift+O |
| Fokus na susedni panel | Alt+strelica (ili klik) |
| Promeni veličinu panela | Alt+Shift+strelica ili prevuci razdelnik mišem |
| Uvećaj panel preko celog taba i nazad | Ctrl+Shift+Z |
| Pretraga | Ctrl+Shift+F; Enter = starije, Shift+Enter = novije, Esc = zatvori |
| Otvori link | Ctrl+klik (sa Ctrl se link podvuče) |
| Dropdown prikaži / sakrij | `rterm --dropdown` (veži na prečicu) |
| Sledeći / prethodni tab | Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+PgDn / Ctrl+PgUp |
| Skok na tab | Alt+1 … Alt+8, Alt+9 = poslednji |
| Pomeri tab levo / desno | Ctrl+Shift+PgUp / Ctrl+Shift+PgDn |
| Preimenuj tab | dupli klik na tab ili Ctrl+Shift+R (prazno ime = automatsko) |
| Podešavanja | Ctrl+Shift+P ili ⚙ |
| Veći / manji / normalan font (privremeno) | Ctrl+= / Ctrl+- / Ctrl+0 |

## Struktura

| Fajl | Uloga |
|---|---|
| `ui/main.slint` | Prozor, crtanje run-ova teksta, kursor, unos tastature |
| `ui/tabbar.slint` | Traka sa tabovima, preimenovanje, dijalog za potvrdu zatvaranja, boje interfejsa |
| `ui/settings.slint` | Prozor Podešavanja |
| `ui/searchbar.slint` | Traka za pretragu |
| `src/main.rs` | Pokretanje, povezivanje Slint callback-a, događaji iz PTY thread-a |
| `src/app.rs` | Stanje aplikacije: tabovi, paneli, raspored, tastatura, prečice, miš, selekcija, skrol, paste |
| `src/layout.rs` | Stablo podela (split): raspored panela, susedi, menjanje veličine |
| `src/search.rs` | Pretraga kroz ekran i istoriju (tekst ili regex) |
| `src/links.rs` | Prepoznavanje i otvaranje linkova (URL + OSC 8) |
| `src/dropdown.rs` | Dropdown režim: jedna instanca preko unix socket-a |
| `src/clipboard.rs` | Clipboard i primary selekcija (arboard, Wayland + X11) |
| `src/mouse.rs` | Prijava miša programima (SGR i X10 format) |
| `src/terminal.rs` | Sesija: PTY + shell + `alacritty_terminal::Term` |
| `src/render.rs` | Mreža ćelija → spojeni "run"-ovi za Slint |
| `src/input.rs` | Tasteri → escape sekvence (strelice, F-tasteri, Ctrl+slovo) |
| `src/config.rs` | `rterm.toml`: struktura, učitavanje, čuvanje |
| `src/prefs.rs` | Primena podešavanja, živo učitavanje, prozor Podešavanja |
| `src/themes.rs` | Ugrađene i korisničke teme |
| `src/theme.rs` | Tema spremna za crtanje: 256 boja, boje interfejsa |
| `src/fonts.rs` | Lista monospace fontova i izbor fonta (fontconfig) |
| `packaging/arch/PKGBUILD` | Arch paket |
| `assets/` | Ikonica i `.desktop` fajl |

## Faze

- [x] **Faza 1**: shell radi, kucanje, boje (16/256/truecolor), bold/italic/underline, kursor, resize, naslov prozora
- [x] **Faza 2**: scrollback (točkić, scrollbar), selekcija, copy/paste, primary, mouse reporting, PKGBUILD
- [x] **Faza 3**: tabovi (novi u istom folderu, naslovi, aktivnost, preimenovanje, premeštanje, potvrda zatvaranja)
- [x] **Faza 4**: config fajl (TOML) sa živim učitavanjem, 8 tema + korisničke, prozor Podešavanja, oblik/treptanje kursora, zoom
- [x] **Faza 5**: split prozora (stablo podela, razdelnici, uvećanje panela) i pretraga (istaknuti pogoci, regex, velika/mala slova)
- [x] **Faza 6**: klikabilni linkovi (URL + OSC 8) i dropdown režim
- [ ] Ideje: desni klik meni, prevlačenje tabova mišem, providnost pozadine
