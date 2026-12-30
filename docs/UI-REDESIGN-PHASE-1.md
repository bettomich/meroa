# MEROA · Phase 01

30 dicembre 2026 · Windows x64 · branch `feature/ui-redesign-phase-1`

## Come provare la build locale

Avvia `src-tauri/target/phase1/meroa.exe`. È una build Release senza installer, con nome MEROA Phase 1 QA e identificatore `com.meroa.phase1qa`. Ha preferenze e istanza separate. Usa lo stesso Codex locale. Il profilo QA su questo PC ha già completato la configurazione iniziale con “Configura più tardi”. La seconda icona può essere nel menu delle icone nascoste. Chiudi la copia di prova con **Esci** dal suo menu. Evita di attivare l’avvio automatico per questa copia temporanea.

La build standard `src-tauri/target/release/meroa.exe` condivide l’identificatore della 0.4.0 installata. Se la prima istanza è già aperta, il secondo avvio richiama quella. Nessuna installazione, modifica dell’avvio automatico, pubblicazione, push o merge. Gli eseguibili sono locali e ignorati da Git.

## Riferimenti e baseline

- `git ls-remote` ha confermato il ramo più avanzato `codex/meroa-v0.4.0-rc` a `b543aa6`. Main e tag v0.3.0 puntano a `39ab2d2`. L’API [latest](https://github.com/bettomich/meroa/releases/latest) ha restituito v0.3.0. Il processo installato è 0.4.0. Versione del progetto invariata.
- Nessun AGENTS.md nel progetto. Consultati README, note RC, documentazione di collegamento, quote, motion, aggiornamenti e licenze. La cartella locale preesistente `docs/benchmarks/` rimane fuori dalle modifiche.
- I tre riferimenti sono lo schizzo “mocuk meroa 1.png”, “image(5).webp” e “image(6).webp”. La misura prima degli interventi in Edge coincide con i due screenshot. Tauri parte nascosto a 388 × 620, poi React misura 372 × 588 e 372 × 658, inclusi i 16 px del puntatore. Il corpo delle impostazioni misura 560 px. La configurazione iniziale di Tauri non definisce la misura finale.
- L’autenticazione rimane delegata a Codex. Il bridge Rust continua a leggere lo stato e pubblicare gli eventi. Le letture manuali e automatiche mantengono lo stesso blocco di concorrenza e la frequenza di cinque minuti. L’updater conserva il controllo settimanale e la conferma prima del download. Nessun servizio, dato dimostrativo o log di credenziali aggiunto all’app.

## Schermate

Screenshot Edge della build di produzione in un profilo temporaneo, a dimensioni logiche effettive. Il test intercetta l’IPC e usa valori sintetici per evitare di esportare dati dell’account.

[Compact](ui-phase-1/compact.png) · [Expanded](ui-phase-1/expanded.png) · [Punti verdi](ui-phase-1/expanded-green.png) · [Impostazioni](ui-phase-1/settings.png) · [Tema chiaro](ui-phase-1/settings-light.png) · [Fine scorrimento](ui-phase-1/settings-end.png)

![Compact](ui-phase-1/compact.png)

## Decisioni di implementazione

- La vista iniziale dopo onboarding è Compact. Il selettore supporta frecce e tooltip. L’unico elemento è OpenAI · Codex. Nessuna opzione fittizia. L’indicatore trasla con la selezione e la pagina è associata alla chiave del provider. Non si può provare un cambio reale con un solo provider.
- `QuotaDial` riceve etichette e residui separatamente. La mappatura 5 ore e settimana è specifica di Codex. In alto la quota breve, in basso quella lunga. Se manca un dato scompare solo l’arco relativo. Lo zero rimane esplicito, con testo e tratto esaurito. Un errore di rete con cache mantiene il residuo, l’avviso e l’età. In assenza di dati si offre il percorso di configurazione. Il dettaglio mantiene tutte le selezioni, anche crediti e ripristino.
- Space Grotesk con cifre tabulari e Doto rimangono locali. Il marchio originale a punti è in alto a sinistra. Nessun nuovo peso o font. Colori e superfici dipendono dai token condivisi. Il tema predefinito segue Windows con matchMedia, i due override usano `meroa.theme.v1` e vengono applicati prima del paint. Il bordo dei punti preserva la visibilità di bianco su chiaro e nero su scuro.
- Header fisso e scorrimento interno. Le preferenze di tray ora sono selezionabili anche dalla scheda System Tray. Le voci disattivate Proteggi utilizzo e Avvisi sono state rimosse dal menu. Informazioni include repository e riferimenti alle licenze come testo selezionabile.
- Il viewport misura il contenuto intrinseco con ResizeObserver e interpola l’altezza in 260 ms. Le dimensioni intere distinte sono inviate a Rust. Su Windows SetWindowPos sposta e ridimensiona insieme senza attivare o cambiare l’ordine delle finestre. L’area utile limita l’altezza. La perdita di focus viene ricontrollata dopo 80 ms perché WebView2 può trasferirlo a un controllo figlio. Al nascondimento si torna a Compact.
- Un solo sistema CSS sopra MotionProvider. Ingresso Flow, scorrimento delle percentuali, conteggio CSS dei crediti interi fino a sette cifre, testo invariato per decimali e infinito, griglia 3 × 3 solo in lettura. Il countdown non viene animato a ogni aggiornamento. Le transizioni si interrompono con Animazioni disattivate, movimento ridotto o finestra nascosta. In assenza di supporto alle proprietà animate si aggiorna direttamente il valore. La conferma dell’updater usa l’altezza intrinseca dove disponibile.
- Tray con numeri bianchi su campo scuro e pixel interi, senza antialiasing o simbolo percentuale. Il disegno dedicato di 100 lascia spazi tra le tre cifre. Il tooltip conserva le percentuali. In automatico si usa il residuo limitante anche con una sola finestra. Se è selezionata esplicitamente la finestra assente, l’icona mostra trattini e il tooltip riporta l’altra quota. Nessuna sostituzione silenziosa della metrica.

## Matrice tray

[101 valori da 0 a 100](ui-phase-1/tray.png), una riga per valore. Da sinistra a destra coppie scuro/chiaro a 16, 20, 24, 28 e 32 pixel fisici, rispettivamente 100%, 125%, 150%, 175% e 200%. Il dettaglio contiene 9, 10, 88, 97, 99 e 100. Le immagini derivano dal raster Rust compositato su due fondi, convertito da BMP in PNG senza interpolazione.

![Casi di controllo](ui-phase-1/tray-detail.png)

## Licenze e dipendenze

Nessuna nuova dipendenza npm o Cargo. Nessun codice copiato da Animate UI, Motion Primitives, Lobe Icons o Simple Icons. I sette SVG [Lucide](https://lucide.dev/license) usati per orologio, calendario, monete, timer, aggiornamento, menu e freccia sono locali. Licenze ISC e MIT incluse in THIRD_PARTY_NOTICES.md. Per Auto Height, Theme Toggler, Page Transition, Motion Grid, Sliding Number, Counting Number e icone sono stati usati comportamenti originali e le icone MEROA e Lucide. Il [repository Animate UI](https://github.com/imskyleen/animate-ui/blob/main/LICENSE.md) e il [pacchetto React](https://github.com/imskyleen/animate-ui/blob/main/packages/react/LICENSE.md) indicano MIT + Commons Clause, Elliot Sutton 2025, con uso commerciale in applicazioni e restrizioni sulla rivendita dei componenti originali. Nessun componente premium incluso.

I due SVG Blossom provengono dal [pacchetto ufficiale OpenAI](https://openai.com/brand/), varianti bianca e nera integrali con spazio libero originale. Logo e marchi appartengono a OpenAI. Il simbolo identifica il provider supportato. MEROA è indipendente. Verificare nuovamente le condizioni del marchio prima della distribuzione commerciale. [Font OFL](../legal/FONT_LICENSES.md) · [Attribuzioni](../legal/THIRD_PARTY_NOTICES.md).


## Verifiche e limiti

| Controllo | RC prima degli interventi | Phase 01 |
| --- | --- | --- |
| Test Node | 24 superati | 26 superati |
| Rust standard | 33 superati, 3 esclusi | 34 superati, 3 esclusi |
| TypeScript, Vite | superati | superati |
| Tauri Windows x64 | eseguibile locale preesistente | entrambe le build Release riuscite |

I tre test Rust esclusi per impostazione predefinita sono stati eseguiti separatamente e superati. Coprono matrice, sorgente Codex reale e metadati GitHub su HTTPS. Nessun lint configurato. Avvisi non bloccanti del linker MSVC e copia della cache incrementale Rust. Due test che controllavano il testo sorgente sono stati adattati per il ritorno alla pagina chiamante e il parametro di geometria. Aggiunti test di rendering per quote con durate arbitrarie, assenti, singole o esaurite e controllo dei tre glifi separati.

- Edge con Playwright, build dist e risposte IPC isolate. Verificati ingresso Compact, Espandi e Comprimi, reset, punti verdi, tastiera, titolo tooltip, cambio IT/EN, persistenza, temi espliciti e di sistema, scroll interno, crediti interi, errore di rete, cache obsoleta, sola quota breve a zero, sola lunga, sincronizzazione, impostazione Animazioni, movimento ridotto, finestra nascosta e area utile simulata di 490 px. Il tooltip è verificato come attributo, senza misurare il popup di Windows.
- Windows e WebView2 reali, profilo QA separato. Avvio, onboarding differito, callback della tray attivata con evento sintetico di rilascio del mouse sulla sola icona QA, poi UI Automation su Espandi, Comprimi, menu e Impostazioni. Rettangoli misurati sul monitor a scala 100% con X 1504. Compact Y 574 e 372 × 450, Expanded Y 436 e 372 × 588, ritorno a Compact e impostazioni Y 366 e 372 × 658. Bordo inferiore a 1024 e finestra attiva ai campionamenti. Riprodotti e corretti la chiusura prematura al trasferimento di focus e i 10 px aggiunti dalla scrollbar orizzontale transitoria. La verifica automatica non certifica ogni fotogramma.
- Restano da verificare manualmente il clic fisico su Esplora risorse, la resa della tray reale in entrambi i temi e a tutte le scale, più monitor con DPI differenti e lettore di schermo. La matrice controlla il rendering prima dell’eventuale ricampionamento della shell. Il test geometrico Rust copre cinque scale. Nessun nuovo login, cambio di avvio automatico, distacco reale della rete, installazione o download di aggiornamento durante i test.

## Revisione icone

Compact ed Expanded condividono logo, selettore e menu. La vista estesa conserva Aggiorna, il cerchio a punti e lo stato nel footer. Le icone delle metriche hanno un tratto continuo, la selezione usa contorno monocromatico e testo in grassetto. Le catture delle due viste sono state aggiornate dopo il test Edge.

## Prestazioni della prima iterazione, prima della revisione icone

| Misura | Prima | Dopo |
| --- | ---: | ---: |
| Eseguibile Windows in byte | 10 953 728 | 10 985 472 |
| JS Vite, kB gzip | 75,34 | 77,49 |
| CSS Vite, kB gzip | 4,69 | 7,72 |
| Edge, CPU renderer in 5 s | 5,18 ms | 3,56 ms |
| Edge, working set renderer in byte | 104 710 144 | 104 480 768 |
| Windows nascosto, CPU in circa 5 s | 0 ms | 31,25 ms |
| Windows nascosto, working set medio | 410,58 MiB | 355,35 MiB |

Eseguibile aumentato di 31 KiB, circa 0,29%. Frontend misurato in due sessioni Edge headless pulite a 372 × 760, tema scuro, stesso snapshot locale, schermata predefinita ferma per cinque secondi. CPU via CDP e memoria dei renderer via Get-Process. Confronto Windows simultaneo dell’installazione 0.4.0 e della build QA nascoste, 11 campioni ogni 500 ms, processo principale e sei processi WebView2 ciascuno, escluso Codex. L’installazione era già in esecuzione e la QA era stata avviata da sei secondi. Il working set include pagine condivise. Il campione breve, la diversa anzianità dei processi e la granularità dei timer non consentono di dedurre un risparmio stabile o escludere regressioni sul lungo periodo.

## Riproduzione

Dalla radice, con Node, Rust, toolchain MSVC e WebView2 della RC. Se mancano le dipendenze eseguire npm ci e popolare la cache Cargo.

```powershell
npm.cmd test
npm.cmd run build
cargo test --locked --offline --manifest-path src-tauri/Cargo.toml
cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --lib export_tray_preview_matrix -- --ignored
npm.cmd run tauri:build
```

Per ripetere le verifiche di sola lettura su Codex autenticato e GitHub con rete disponibile usare `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --lib live_ -- --ignored`. Il flag offline riguarda la risoluzione dei pacchetti Cargo. La matrice BMP è in `src-tauri/target/tray-preview.bmp`.

Per la verifica UI facoltativa serve Edge e una copia locale di playwright-core risolvibile da Node, per esempio tramite NODE_PATH. È stato usato il runtime Playwright già sul PC, versione 1.66.0-alpha-2026-11-18. Eseguire `node scripts/check-widget.cjs` dopo la build. Le catture finiscono in `src-tauri/target/ui-check`. L’opzione `before` richiede la dist della RC copiata in `src-tauri/target/ui-before`.

Per rigenerare la build con identità distinta, chiudere l’eventuale istanza QA e compilare prima della build standard.

```powershell
New-Item -ItemType Directory -Force src-tauri/target/phase1
'{"identifier":"com.meroa.phase1qa","productName":"MEROA Phase 1 QA"}' | Set-Content src-tauri/target/qa.json
npm.cmd run tauri:build -- --config src-tauri/target/qa.json
if ($LASTEXITCODE -eq 0) { Copy-Item src-tauri/target/release/meroa.exe src-tauri/target/phase1/meroa.exe }
```

SHA-256 della copia QA consegnata localmente `C2E7C415AB77A17DA914C76776A6F59EA9E12CEF0115D6F4C5FA07E8F82A93D7`.

## Rollback

Chiudere la copia QA dal menu Esci. L’installazione precedente continua a funzionare. Per tornare ai sorgenti RC, salvare prima eventuali nuovi lavori e usare `git switch codex/meroa-v0.4.0-rc`. Ricompilare da quel ramo se necessario. Nessuna migrazione distruttiva. La RC ignora la nuova chiave del tema. Non cancellare le cartelle di Codex o i dati dell’installazione principale.
