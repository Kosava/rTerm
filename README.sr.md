# rTerm

**Brz, lagan terminal za Linux (Wayland i X11), napisan u Rustu sa Slint interfejsom.** Tabovi, deljenje
prozora na panele, pretraga kroz istoriju, klikabilni linkovi, dropdown režim kao Yakuake/Guake i teme koje
se menjaju uživo. Emulaciju terminala radi `alacritty_terminal`, isto jezgro kao u Alacritty-ju.

[English](README.md) · Licenca: [GPL-3.0](LICENSE)

## Mogućnosti

- **Tabovi:** novi tab se otvara u istom folderu, naslovi prate program koji radi, oznaka aktivnosti u
  pozadinskom tabu, preimenovanje, premeštanje i potvrda pre zatvaranja taba u kome nešto radi.
- **Paneli:** svaki tab se deli desno ili dole koliko god puta treba. Razdelnici se prevlače mišem, a jedan
  panel može privremeno da se uveća preko celog taba.
- **Pretraga** kroz ekran i celu istoriju: svi pogoci su istaknuti, uz brojač, razlikovanje velikih i malih
  slova i regularne izraze.
- **Linkovi:** Ctrl+klik otvara adrese iz teksta i OSC 8 linkove (`ls --hyperlink=auto`, gcc, systemd).
- **Dropdown režim:** `rterm --dropdown` pokazuje i sakriva terminal na vrhu ekrana, a sesije ostaju žive.
- **8 tema** i tvoje sopstvene. Boje trake sa tabovima i Podešavanja se izvode iz teme.
- **Podešavanja uživo:** prozor Podešavanja (Ctrl+Shift+P) ili `rterm.toml`. Svaka izmena, pa i izmena
  fajla, vidi se odmah, bez restarta.
- **Boje i tekst:** 16, 256 i truecolor boje; bold, italic i underline; kursor kao blok, crta ili
  podvlaka, sa treptanjem ili bez njega.
- **Miš i clipboard:** selekcija reči i linija, primary selekcija i srednji klik, desni klik kao u Windows
  Terminal-u (kopira ili nalepi) i prijava miša programima (htop, mc, vim…).

## Instalacija

### Arch Linux (AUR)

```sh
yay -S rterm        # poslednje izdanje
yay -S rterm-git    # poslednji main
```

(`paru` radi isto.) PKGBUILD-ovi su u [`packaging/aur/`](packaging/aur/).

### Arch Linux (iz ovog repozitorijuma)

```sh
git clone https://github.com/Kosava/rTerm.git
cd rTerm/packaging/arch
makepkg -si
```

Paket instalira `/usr/bin/rterm`, `.desktop` fajl i ikonicu, pa se rTerm pojavljuje u meniju aplikacija.

Za gradnju treba `rust` (ili `rustup`) i `fontconfig`. Preporučeni font je `ttf-jetbrains-mono`; ako ga nema,
rTerm uzima sistemski `monospace` font.

### Iz izvornog koda

```sh
cargo build --release
./target/release/rterm
```

Za razvoj je dovoljno `cargo run --release` iz korena projekta. Na drugim distribucijama, pored Rust-a, trebaju
razvojni paketi za fontconfig, freetype, OpenGL (libglvnd), Wayland, xkbcommon i X11 (libx11, libxcursor,
libxrandr, libxi).

## Komandna linija

| Komanda | Radi |
|---|---|
| `rterm` | običan prozor |
| `rterm --dropdown` | dropdown terminal; ponovni poziv ga sakriva ili pokazuje |
| `rterm --version` | verzija |
| `rterm --help` | pomoć |

## Podešavanja

Otvaraš ih sa **Ctrl+Shift+P** ili dugmetom ⚙ u traci sa tabovima. Svaka izmena se odmah vidi u terminalu.
„Sačuvaj“ upisuje u config, a „Otkaži“ (ili Esc) vraća kako je bilo.

Isto se može menjati i direktno u **`~/.config/rterm/rterm.toml`**, koji se pravi pri prvom pokretanju.
Izmene fajla se primenjuju same od sebe, bez restarta. Ako fajl ima grešku, rTerm je prikaže na dnu prozora i
zadrži prethodna podešavanja. Poštuje se `$XDG_CONFIG_HOME`.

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

[dropdown]
width = 100        # % širine ekrana
height = 45        # % visine ekrana
```

### Teme

Ugrađene: Catppuccin Mocha, Catppuccin Latte, Dracula, Gruvbox Dark, Nord, Tokyo Night, Solarized Dark i
One Dark.

Svoju temu napravi kao `~/.config/rterm/themes/<ime>.toml`. Primer je `moja-tema.toml.example` u istom
folderu. Tema sa istim imenom kao ugrađena je zamenjuje, a i izmene tema se primenjuju odmah.

## Dropdown (kao Yakuake / Guake)

```sh
rterm --dropdown
```

Prvi poziv pokreće terminal bez okvira na vrhu ekrana. Svaki sledeći poziv ga sakrije ili pokaže, a sesije,
tabovi i paneli ostaju živi dok je sakriven. Zato se ta komanda veže na prečicu. Veličina (u % ekrana) se
podešava u Podešavanjima ili u `[dropdown]` u `rterm.toml`.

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

Na Wayland-u program ne sme sam da bira gde mu je prozor; to radi kompozitor, pa je u pravilu potreban
`MoveTo`. Ako širina nije 100 %, upiši `x` tako da prozor bude na sredini (npr. za 80 % na ekranu od 1920 px:
`x="192"`). Na X11 rTerm sam postavi i položaj. Običan rTerm ima app_id `rterm`.

## Linkovi

Drži **Ctrl** i pređi mišem preko linka: podvuče se, a kursor postane ruka. **Ctrl+klik** ga otvara u
podrazumevanom programu (`xdg-open`).

- Prepoznaju se adrese u tekstu: `https://`, `http://`, `ftp://`, `file://`, `mailto:`, `ssh://`, `git://`,
  `gemini://`. Interpunkcija na kraju („…/strana).“) se odseca.
- Rade i OSC 8 linkovi koje programi sami označe (npr. `ls --hyperlink=auto`, gcc, systemd).
- Iz bezbednosnih razloga otvaraju se samo navedene šeme.

## Pretraga

Ctrl+Shift+F otvara traku u uglu aktivnog panela. Traži se kroz ceo ekran i istoriju; svi vidljivi pogoci su
istaknuti, a trenutni jače. Brojač pokazuje „trenutni/ukupno“.

- **Aa:** razlikuj velika i mala slova. Kad je isključeno, važi „pametno“ pravilo: upit sa velikim slovom se
  ipak traži tačno.
- **.\*:** upit je regularni izraz (npr. `err(or)?\b`), inače običan tekst.

## Prečice

| Akcija | Kako |
|---|---|
| Kopiraj / nalepi | Ctrl+Shift+C / Ctrl+Shift+V |
| Primary selekcija | označi mišem, nalepi srednjim klikom |
| Desni klik (kao Windows Terminal) | ako je nešto označeno, kopira; inače nalepi |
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

## Fajlovi

| Fajl | Sadržaj |
|---|---|
| `~/.config/rterm/rterm.toml` | podešavanja |
| `~/.config/rterm/themes/*.toml` | tvoje teme (primer: `moja-tema.toml.example`) |
| `$XDG_RUNTIME_DIR/rterm-dropdown.sock` | veza sa dropdown instancom koja radi |

## Za programere

| Fajl | Uloga |
|---|---|
| `ui/main.slint` | prozor, crtanje run-ova teksta, kursor, unos tastature |
| `ui/tabbar.slint` | traka sa tabovima, preimenovanje, dijalog za potvrdu zatvaranja, boje interfejsa |
| `ui/settings.slint` | prozor Podešavanja |
| `ui/searchbar.slint` | traka za pretragu |
| `src/main.rs` | pokretanje, povezivanje Slint callback-a, događaji iz PTY thread-a |
| `src/app.rs` | stanje aplikacije: tabovi, paneli, raspored, tastatura, prečice, miš, selekcija, skrol, paste |
| `src/layout.rs` | stablo podela (split): raspored panela, susedi, menjanje veličine |
| `src/search.rs` | pretraga kroz ekran i istoriju (tekst ili regex) |
| `src/links.rs` | prepoznavanje i otvaranje linkova (URL + OSC 8) |
| `src/dropdown.rs` | dropdown režim: jedna instanca preko unix socket-a |
| `src/clipboard.rs` | clipboard i primary selekcija (arboard, Wayland + X11) |
| `src/mouse.rs` | prijava miša programima (SGR i X10 format) |
| `src/terminal.rs` | sesija: PTY + shell + `alacritty_terminal::Term` |
| `src/render.rs` | mreža ćelija → spojeni „run“-ovi za Slint |
| `src/input.rs` | tasteri → escape sekvence (strelice, F-tasteri, Ctrl+slovo) |
| `src/config.rs` | `rterm.toml`: struktura, učitavanje, čuvanje |
| `src/prefs.rs` | primena podešavanja, živo učitavanje, prozor Podešavanja |
| `src/themes.rs` | ugrađene i korisničke teme |
| `src/theme.rs` | tema spremna za crtanje: 256 boja, boje interfejsa |
| `src/fonts.rs` | lista monospace fontova i izbor fonta (fontconfig) |
| `packaging/arch/PKGBUILD` | Arch paket |
| `assets/` | ikonica i `.desktop` fajl |

### Faze razvoja

- [x] **Faza 1:** shell radi, kucanje, boje (16/256/truecolor), bold/italic/underline, kursor, resize, naslov prozora
- [x] **Faza 2:** scrollback (točkić, scrollbar), selekcija, copy/paste, primary, mouse reporting, PKGBUILD
- [x] **Faza 3:** tabovi (novi u istom folderu, naslovi, aktivnost, preimenovanje, premeštanje, potvrda zatvaranja)
- [x] **Faza 4:** config fajl (TOML) sa živim učitavanjem, 8 tema + korisničke, prozor Podešavanja, oblik/treptanje kursora, zoom
- [x] **Faza 5:** split prozora (stablo podela, razdelnici, uvećanje panela) i pretraga (istaknuti pogoci, regex, velika/mala slova)
- [x] **Faza 6:** klikabilni linkovi (URL + OSC 8) i dropdown režim
- [ ] Ideje: desni klik meni, prevlačenje tabova mišem, providnost pozadine

## Licenca

[GPL-3.0-or-later](LICENSE). rTerm koristi [Slint](https://slint.dev) pod njegovom GPL-3.0 licencom i
[alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0).
