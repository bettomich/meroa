# MEROA — Onboarding e autenticazione locale

Implementazione locale, 29 ottobre 2026. Nessun push, release o pubblicazione.
L'audit iniziale resta in `AUTH_ONBOARDING_AUDIT.md` come riferimento storico.

## Percorso dell'utente

1. Aprire il setup Windows. Il singolo EXE NSIS include English e Italian,
   preseleziona la lingua Windows quando disponibile e consente la scelta manuale.
2. Avviare MEROA. Una nuova installazione mostra il benvenuto automaticamente,
   nella lingua UI Windows: italiano per IT, inglese per le altre lingue. Una
   scelta manuale già salvata nell'app ha priorità e si applica immediatamente.
3. Premere **Continua**. MEROA cerca Codex e controlla la sessione esistente.
   Se la sessione è già utilizzabile, legge direttamente quote aggiornate.
4. Se richiesto, premere **Accedi con ChatGPT** e completare l'accesso nella pagina
   ufficiale aperta nel browser. Non occorre inserire credenziali in MEROA.
   È possibile riaprire il browser o annullare l'accesso.
5. Attendere la verifica delle quote. L'account riconosciuto senza dati disponibili
   è uno stato distinto; non viene mostrato come collegamento verificato.
6. Confermare lingua e avvio facoltativo con Windows. Per una nuova installazione
   l'avvio automatico è disattivato. **Apri MEROA** conclude il percorso.
7. Ritrovare l'icona vicino all'orologio Windows, eventualmente dietro la freccia
   delle icone nascoste (^). Un clic apre il popover consueto.

**Configura più tardi** porta alle preferenze senza inventare quote o richiedere
Reserve. Se un login è pendente, viene prima annullato. Il collegamento si può
riprendere da **Impostazioni → Collega ChatGPT → Apri configurazione**. Anche il
menu nativo della tray apre ora le impostazioni esistenti nella lingua scelta.

Le installazioni con preferenze precedenti conservano il comportamento tray-first
e possono aprire la nuova configurazione dalle impostazioni. L'onboarding concluso
o rimandato non ricompare automaticamente a ogni avvio. Se l'archiviazione locale è
bloccata, le scelte funzionano nella sessione corrente e viene segnalato il mancato
salvataggio.

## Quando Codex non è presente

MEROA offre una guida in tre istruzioni: aprire la pagina ufficiale Windows,
installare l'app desktop tramite il download ufficiale, aprirla una volta e tornare
in MEROA per premere **Ricontrolla**. Non serve creare progetti o avviare attività.

Non è stato aggiunto un installatore automatico: la procedura CLI ufficiale può
richiedere l'esecuzione di uno script, mentre l'integrazione di download, integrità,
aggiornamenti e distribuzione del runtime non rientra nel minimo approvato. Il
percorso grafico completo su Windows pulito deve ancora essere verificato.

La ricerca è circoscritta alle installazioni desktop note, al percorso standalone
Windows documentato, al relativo cache di pacchetto e ai percorsi npm standard.
Per la distribuzione Store viene interrogato soltanto il pacchetto ufficiale
`OpenAI.Codex`, con una query locale limitata nel tempo, e vengono controllati
percorsi eseguibili fissi al suo interno. Nessuna scansione generale o ricerca nel
PATH. I layout Store e le installazioni personalizzate restano da validare su
macchine rappresentative; il messaggio nell'app non promette compatibilità con
qualsiasi distribuzione.

## Confini dell'autenticazione

MEROA usa soltanto il flusso gestito dal Codex locale. Non gestisce callback OAuth,
non chiede password, API key o token e non legge `auth.json`. Un metodo di accesso
diverso da ChatGPT viene spiegato senza sostituirne automaticamente le credenziali.
Una sessione scaduta può essere ricollegata su richiesta esplicita.

Account, quote e verifica sono separati. La conferma richiede una nuova risposta
normalizzata del provider: un evento di login riuscito o dati in cache non bastano.
Il polling non concorre con l'accesso. In caso di errore dopo una lettura valida,
i dati conservati sono indicati subito come non aggiornati; in caso di perdita
dell'autenticazione vengono scartati.

Le credenziali restano gestite da Codex, che può conservarle e rinnovarle nei propri
archivi condivisi. L'URL pendente di login rimane solo nella memoria del backend
e non viene passato al frontend o registrato nei log. Vedere `PRIVACY.md`.

## Installer e lingua

Configurazione: `bundle.windows.nsis.languages = ["English", "Italian"]` e
`displayLanguageSelector = true`. Il primo elemento è il fallback. L'installer
usa i file `src-tauri/nsis/English.nsh` e `Italian.nsh` per i messaggi aggiuntivi,
con segnaposti del prodotto corretti e istruzioni comprensibili in entrambe le lingue.
L'installer
ricorda separatamente la propria scelta di lingua; questa non viene importata
automaticamente nelle preferenze React. L'app legge la lingua UI Windows e usa
la sua preferenza manuale persistente.

Menu tray, tooltip, errori del provider, onboarding, controlli, unità temporali e
attributo HTML `lang` seguono IT/EN. Le pagine di OpenAI, SmartScreen e il setup
Microsoft WebView2 mantengono la propria localizzazione. L'installer MEROA resta
non firmato; se WebView2 manca, la modalità corrente richiede Internet per
scaricarlo. La lingua non cambia queste condizioni.

## Verifica automatica e simulata

- `npm test`: controlli esistenti e nuovi test di persistenza lingua, avvio iniziale,
  setup rimandato, migrazione delle preferenze e autostart esplicito. Una parte dei
  controlli preesistenti è statica sul sorgente.
- `cargo test --locked --offline`: parser limitato, scoperta eseguibili, separazione
  account/quote, autenticazione già presente, sessione scaduta, login gestito,
  annullamento, URL sicuri e fallimento del refresh. Le transizioni di login sono
  provate con provider simulati, senza avviare accessi reali.
- Chromium con Playwright incluso nel runtime locale, su `127.0.0.1:1421`, con
  bridge Tauri simulato: benvenuto italiano, IT → EN → IT e ricaricamento, login in
  attesa e riapertura, conferma solo con dati validi, autostart inizialmente spento,
  configurazione rimandata e riapertura dalle impostazioni, Codex mancante,
  incompatibile, quote assenti ed errore di rete, annullamento prima di rimandare.
  Finestra 400×650 e 400×400, pulsanti raggiungibili, nessun errore console o overlay.
  Il plugin Browser non era disponibile; è stato usato Playwright già incluso,
  senza installare nuove dipendenze. Questi test non sostituiscono WebView2 nativo.

Gli screenshot e lo script QA sono nella cartella delle visualizzazioni della chat,
fuori dai sorgenti versionati. Le verifiche manuali sotto non sono dichiarate
superate.

Risultati finali del 29 ottobre 2026:

| Verifica eseguita | Risultato |
| --- | --- |
| `npm test` | 24 superati |
| `cargo test --locked --offline` | 32 superati, 3 esclusi dalla suite standard |
| Test opzionale `live_codex_source_exposes_at_least_one_supported_window`, eseguito separatamente | Superato: lettura reale delle quote con la sessione Codex già presente; nessun login o logout avviato |
| TypeScript e Vite produzione | Build riuscita |
| `npm run tauri -- build --bundles nsis -- --offline` | Compilazione Windows x64 e singolo installer NSIS IT/EN riusciti |
| QA Chromium con bridge Tauri simulato | 8 gruppi di controlli superati, nessun errore console; schermate e interazioni verificate a 400×650 e 400×400 |
| Ispezione installer generato | English e Italian incluse, selettore attivo, messaggi personalizzati senza segnaposti del prodotto irrisolti |

Il test live Codex è escluso per impostazione predefinita ma è stato eseguito
esplicitamente dopo la suite. Gli altri due test opzionali (matrice visuale tray e
HTTPS GitHub) non sono stati rilanciati. Non è stato completato un nuovo login
browser reale. La build ha emesso avvisi informativi del linker/cache hard-link;
non hanno impedito test o compilazione.

Artefatti locali: `src-tauri/target/release/meroa.exe` e
`src-tauri/target/release/bundle/nsis/MEROA_0.3.0_x64-setup.exe`.
Il nome conserva la versione del progetto; questa build di prova non è il vecchio
installer 0.3.0 pubblicato. Non sono stati aggiornati i checksum della release
pubblica, né eseguiti installer durante la validazione.

## Prova personale su Windows

Per provare senza installare, chiudere MEROA dal menu **Esci** e aprire il nuovo
`src-tauri/target/release/meroa.exe`. Se esistono preferenze precedenti, aprire il
percorso dalle impostazioni. Per verificare un vero primo avvio e l'installer,
usare una VM o un diverso utente Windows con dati app puliti; non occorre eliminare
le credenziali Codex dell'utente principale.

1. Provare il singolo setup su Windows IT e EN; cambiare lingua nel selettore.
2. Con Codex autenticato, verificare che non venga richiesto inutilmente il login
   e che la conferma arrivi dopo la lettura delle quote.
3. Con un account di prova disconnesso, premere **Accedi con ChatGPT**, completare
   il browser e verificare il ritorno automatico. Provare anche annulla e riapri.
4. Senza Codex, seguire la guida ufficiale e verificare il ricontrollo dopo la sua
   installazione. Se la distribuzione non è riconosciuta, registrarla come limite.
5. Con un account di prova non valido, verificare il ricollegamento. Non revocare
   la sessione dell'account di lavoro per questo test.
6. Disconnettere la rete nella VM e riprovare: nessun falso successo o percentuale
   inventata; ripristinare la rete e usare **Ricontrolla**.
7. Cambiare IT → EN → IT, chiudere e riaprire MEROA: lingua conservata. Provare
   autostart OFF e ON con un vero riavvio di Windows.
8. Verificare tastiera, lettore schermo, DPI 100/125/150/200%, passaggio al browser
   e comportamento della finestra senza perdita del percorso.
9. Disinstallare e reinstallare nella VM, con e senza cancellazione dei dati app.
   Verificare preferenze coerenti, voce autostart rimossa e credenziali Codex intatte.

Non sono state eseguite installazioni, disinstallazioni o modifiche alle impostazioni
Windows dell'utente durante l'implementazione. Nessun nuovo installer è pubblicato.
