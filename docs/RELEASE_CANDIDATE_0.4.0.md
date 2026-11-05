# MEROA 0.4.0 — sorgenti della candidata

Questi sorgenti preparano la versione 0.4.0. Non rappresentano una dichiarazione
di rilascio stabile: i test manuali Windows sono ancora necessari. La release
pubblica 0.3.0 e i suoi tag, installer e documenti rimangono invariati.

## Cosa include

La candidata include onboarding, rilevamento locale Codex, collegamento browser
gestito da Codex, verifica aggiornata delle quote, italiano/inglese e scelta
esplicita dell'avvio con Windows. Conserva quote, tray, refresh, preferenze e
controllo aggiornamenti esistenti. Reserve, Pace e Smart Alerts sono esclusi.
Non sono stati aggiunti un updater firmato o nuove funzioni durante la
preparazione del codice per GitHub.

`website/` è un workspace locale separato. Installer, eseguibili, cache, log,
database, simboli di debug e rapporti della macchina di compilazione non sono
inclusi in questa pubblicazione dei sorgenti. I file nella cartella `release/`
superiore documentano la release pubblica precedente, non questa candidata.

## Compilazione da sorgente su Windows x64

Occorrono Node.js/npm, Rust con target MSVC, gli strumenti C++/SDK di Windows
richiesti da Tauri 2 e WebView2 per eseguire l'app. La validazione locale ha usato
Node.js 24.18.0, npm 11.16.0 e rustc/Cargo 1.98.0. I file lock sono inclusi:
non aggiornare le dipendenze durante la riproduzione della candidata.

Da PowerShell, nella cartella del progetto:

```powershell
npm ci
npm test
node node_modules/typescript/bin/tsc --noEmit --incremental false
Push-Location src-tauri
cargo fetch --locked --target x86_64-pc-windows-msvc
& ../scripts/With-PrivateRustPaths.ps1 -Command cargo -CommandArguments @('test', '--locked', '--offline')
Pop-Location
& ./scripts/With-PrivateRustPaths.ps1 -Command npm.cmd -CommandArguments @('run', 'tauri', '--', 'build', '--bundles', 'nsis', '--', '--locked', '--offline')
```

La prima preparazione delle dipendenze richiede Internet. `--offline` riguarda
Cargo, dopo il download della cache: Tauri può comunque dover recuperare il
componente ufficiale NSIS. Il bundler richiama la build frontend di produzione.
Non sono richieste credenziali Codex per compilare o eseguire i test standard.

Il risultato atteso è
`src-tauri/target/release/bundle/nsis/MEROA_0.4.0_x64-setup.exe`.
Il setup contiene italiano e inglese e installa per il singolo utente. Se manca
WebView2, la configurazione corrente scarica il bootstrapper ufficiale Microsoft.

Il wrapper normalizza i percorsi personali Rust in `/meroa`, `/cargo-home`,
`/rustup-home` e `/build-user`. Conserva i riferimenti a file e righe e non
disattiva le protezioni Windows. Per il debug si possono ricondurre i prefissi
ai percorsi locali. Non è garantita l'identità byte per byte fra compilazioni
eseguite con toolchain o strumenti Windows differenti.

## Controlli automatici già eseguiti

- 24 test frontend superati e controllo TypeScript riuscito.
- Compilazione Rust dagli ultimi sorgenti: 33 test standard superati, 3 test
  opzionali esclusi. Il test HTTPS GitHub è stato eseguito separatamente ed è
  passato; lettura reale Codex e matrice visuale tray non sono state ripetute.
- Verifica del passaggio aggiornamenti 0.3.0 → 0.4.0 con metadati simulati:
  versione e URL riconosciuti; la 0.4.0 non viene proposta nuovamente a sé stessa.
- Build Windows x64 e generazione installer NSIS IT/EN riuscite.
- Scansione Defender dell'eseguibile e dell'installer locali completata senza
  minacce, con protezione in tempo reale attiva. Questo risultato non misura la
  reputazione SmartScreen e non sostituisce una scansione della build che sarà
  effettivamente distribuita.
- Nessun riscontro nella ricerca mirata di credenziali e percorsi personali nei
  file e nelle stringhe degli artefatti controllati.

## Dipendenze e sicurezza

Sono stati aggiornati soltanto Vite 7.3.6 → 7.3.7 e source-map-js 1.2.1 → 1.2.2,
entrambi strumenti di sviluppo. Il controllo npm del 5 novembre 2026, completo
e limitato alla produzione, non segnala vulnerabilità dopo le correzioni.

Le 503 dipendenze di registro del lock Rust sono state confrontate con OSV/RustSec.
Gli avvisi glib e Tokio/AsyncFd riguardano rispettivamente un componente escluso
dall'albero Windows e funzioni Unix non compilate per questo target. Restano
cinque avvisi di manutenzione sulle dipendenze transitive UNIC presenti anche
su Windows. Gli avvisi di manutenzione proc-macro-error e zbus/zvariant non
appartengono all'albero Windows. Questi riscontri non sono stati nascosti o
presentati come assenza assoluta di avvisi; vanno monitorati negli aggiornamenti
a monte.

L'app e l'installer locali non hanno firma Authenticode. `MEROA` nei metadati è
il nome del progetto, non un editore crittograficamente verificato. Il messaggio
«Windows ha protetto il PC» segnalato sul Lenovo è coerente con SmartScreen;
non è stato documentato un nome di minaccia antivirus. Un codice non firmato e
sconosciuto può ancora ricevere avvisi o blocchi, compreso Smart App Control.
Non disattivare le protezioni per far superare il collaudo.

In caso di un effettivo rilevamento errato, conservare il file esatto, il suo
hash e il nome della minaccia e usare il percorso Software developer del
[portale ufficiale Microsoft](https://www.microsoft.com/en-us/wdsi/filesubmission).
Nessuna richiesta di analisi è stata inviata durante la preparazione.

## Prove manuali prima della release

- Installazione pulita Windows 10/11 x64, italiano/inglese, WebView2 presente e
  assente, aggiornamento da 0.1.0 e 0.3.0, disinstallazione e reinstallazione.
- Lenovo con protezioni attive: annotare testo, editore e prodotto che genera
  l'avviso; distinguere reputazione SmartScreen e rilevamento antivirus.
- Nuovo accesso browser ChatGPT, sessione scaduta, annullamento, ritorno alla
  finestra, Codex assente e distribuzioni ufficiali supportate.
- Quote e refresh reali, rete assente e recupero, nessun falso successo.
- Persistenza della lingua e delle preferenze, avvio automatico OFF/ON dopo un
  vero riavvio Windows, tray, più monitor, DPI e accessibilità.
- Smart App Control su un dispositivo dove è già attivo, senza cambiare la policy.

Restano rinviati due difetti preesistenti: la tray può mostrare indisponibilità
quando il provider restituisce una sola delle due quote; la pagina Informazioni
non visualizza il numero accanto alla dicitura della versione. Nessuno dei test
manuali sopra è dichiarato superato dalla sola pubblicazione dei sorgenti.

Per i dettagli dell'autenticazione e dei dati trattati consultare
[PRIVACY.md](../PRIVACY.md), [il provider Codex](CODEX_USAGE_SOURCE.md) e
[la documentazione onboarding](ONBOARDING.md).
