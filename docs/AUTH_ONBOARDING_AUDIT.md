# MEROA — Audit autenticazione, installazione e onboarding

Data: 28 ottobre 2026. Versione analizzata: 0.3.0.
Stato: fasi A e B completate; implementazione subordinata all'approvazione richiesta nella fase C.

## Risposte alle otto domande

1. **Si può collegare facilmente ChatGPT oggi?** Solo quando esiste già un'installazione Codex riconosciuta con autenticazione compatibile: MEROA tenta direttamente la lettura delle quote. Non esiste un'interfaccia di collegamento.
2. **Senza strumenti tecnici da configurare?** Con Codex già pronto, sì. Su un computer privo di Codex, oggi no: MEROA non distribuisce né installa il runtime. Una procedura grafica ufficiale va verificata dall'installazione fino alla scoperta dell'eseguibile; non basta collegare una pagina di download.
3. **Accesso browser supportato?** Sì: l'app-server documenta `account/login/start` con tipo `chatgpt`, restituisce un indirizzo da aprire e gestisce il callback. La presenza dei tipi necessari è confermata anche nello schema generato dal Codex locale. Il completamento reale non è stato provato. [Protocollo ufficiale](https://learn.chatgpt.com/docs/app-server).
4. **Passaggi indispensabili?** Installare MEROA; disporre di Codex compatibile; quando necessario scegliere «Accedi con ChatGPT» e completare l'accesso ufficiale; attendere una lettura valida delle quote; confermare le preferenze. Se la sessione è già utilizzabile, saltare l'accesso.
5. **Installer consigliato?** Conservare NSIS e aggiungere italiano e inglese allo stesso EXE.
6. **Onboarding da modificare?** Oggi manca interamente. Servono benvenuto visibile, rilevamento, collegamento/verifica, preferenze e indicazione di dove ritrovare MEROA nella tray.
7. **Rischi?** Percorsi e versioni Codex differenti, sessioni non condivise fra ambienti, errori indistinti, autenticazione condivisa con altri client, persistenza incoerente, finestre nascoste durante l'accesso, SmartScreen e dipendenza WebView2.
8. **Minimo consigliato?** Tre schermate, login gestito da Codex, verifica reale, stato utilizzabile senza Codex, i18n persistente e NSIS multilingua. Nessun download automatico del runtime nella prima iterazione.

## Evidenze e percorso attuale

Esaminati README, PRIVACY, documentazione in `docs/`, note/build information della release, configurazione Tauri, provider Rust, interfaccia React, dizionari, preferenze e test. Non è presente un documento separato completo di specifica UX/design: i riferimenti disponibili sono il codice, gli asset e le note esistenti, oltre ai requisiti di questo intervento.

- Tauri 2, Rust, React 19 e TypeScript; versione applicativa 0.3.0. Nessun framework i18n aggiuntivo necessario.
- `src-tauri/tauri.conf.json`: target `nsis`, finestra inizialmente invisibile, senza taskbar, non ridimensionabile. Nessuna configurazione delle lingue installer.
- Lo script NSIS già generato conferma English, selettore disattivato, installazione WebView2 tramite `downloadBootstrapper` e conservazione della lingua installer nel registro.
- `src-tauri/src/codex_usage.rs`: scoperta limitata a `%LOCALAPPDATA%\OpenAI\Codex\bin`; avvio con percorso assoluto, nessuna ricerca nel PATH. Canonicalizzazione e limiti di input sono già presenti.
- Per ogni lettura viene creato un processo figlio, inviate inizializzazione e richiesta quote, poi terminato il processo. Timeout di risposta: 20 secondi. Nessuna lettura diretta di `auth.json` nel codice del provider.
- L'autenticazione è dedotta dagli errori della lettura quote, cercando parole nel messaggio. Non vengono interrogati separatamente account e modalità di autenticazione.
- Le quote vengono normalizzate nelle finestre da 300 e 10080 minuti; priorità al bucket `codex`. Nessuna finestra riconosciuta produce `InvalidResponse`, anche se l'account potrebbe essere autenticato.
- Lettura all'avvio e ogni cinque minuti, con aggiornamento manuale. Dopo un errore un precedente risultato resta classificato disponibile fino a dieci minuti di anzianità; successivamente diventa obsoleto. Non è una verifica di collegamento appena riuscita.
- `src/App.tsx`: schermate home, impostazioni e informazioni. Nessun onboarding, login o istruzione per installare Codex. Il dettaglio dell'errore è prevalentemente nel tooltip e nel testo accessibile.
- `src/autostart.ts`: al primo caricamento attiva l'avvio con Windows, prima di una scelta esplicita nell'interfaccia.

Il percorso attuale è: setup inglese → avvio silenzioso nella tray, eventualmente fra le icone nascoste → ricerca manuale dell'icona → tentativo automatico quote → valori se tutto è pronto, oppure stato generico. La guida installazione non accompagna l'utente nel soddisfare il prerequisito Codex.

## Autenticazione: confermato e da verificare

La documentazione ufficiale espone lettura account, login browser gestito, annullamento e lettura quote. Il device code è un'alternativa, soggetta alle condizioni indicate nella documentazione di autenticazione. Per MEROA si propone esclusivamente l'autenticazione gestita: nessuna gestione esterna di token. [App-server](https://learn.chatgpt.com/docs/app-server), [autenticazione](https://learn.chatgpt.com/docs/auth).

Codex conserva e rinnova le proprie credenziali; la condivisione della cache dipende dall'ambiente. La sessione web di ChatGPT non equivale a una sessione locale già disponibile. Windows nativo e WSL possono avere directory Codex diverse. [Autenticazione](https://learn.chatgpt.com/docs/auth), [Windows](https://learn.chatgpt.com/docs/app/windows).

**Verifica locale statica:** trovato un `codex.exe` nell'albero previsto dal provider. `--version` restituisce `0.164.0-alpha.11.1`; `app-server --help` funziona e descrive il comando come sperimentale. La generazione offline degli schemi è riuscita; `LoginAccountParams`, `LoginAccountResponse` e `GetAccountParams` includono i tipi necessari. Output in `src-tauri/target/audit-auth-schema/`, escluso dal versionamento. I comandi hanno emesso avvisi di accesso negato per directory temporanee/alias di Codex nella sandbox; non hanno impedito l'esportazione. Non sono stati richiesti token né aperto un login.

**Compatibilità ancora da provare:** sessione reale, completamento browser, rinnovo scaduto, lettura quote end-to-end, versioni stabili precedenti, distribuzioni npm/Store/standalone e installazione su computer pulito. La presenza dello schema non dimostra il successo di questi percorsi.

Il percorso Windows oggi documentato per l'installer CLI standalone è `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`, diverso da quello cercato da MEROA. La cache dei pacchetti è separata: vanno verificati anche launcher e collegamenti, senza ampliare indiscriminatamente i percorsi eseguibili ammessi. [Variabili ufficiali](https://learn.chatgpt.com/docs/config-file/environment-variables).

## Problemi, priorità e soluzioni

P0 = impedisce il collegamento o può dare una conferma ingannevole; P1 = necessario per una V1 comprensibile e coerente; P2 = miglioramento successivo.

| Problema osservato | Priorità | Soluzione proposta | Impatto sull'utente |
| --- | --- | --- | --- |
| Nessun collegamento guidato | P0 | Aggiungere rilevamento account e accesso gestito dal provider | Può collegarsi senza terminale quando il runtime è pronto |
| Ricerca Codex in un solo albero | P0 | Resolver circoscritto per installazioni ufficiali verificate, controllo compatibilità e messaggio distinto per versione non supportata | Evita falsi «Codex non disponibile» |
| Nessun percorso completo quando manca Codex | P0 | Istruzioni grafiche verso la distribuzione ufficiale verificata, pulsante ricontrollo e possibilità di continuare senza quote | Comprende cosa manca; prerequisito ancora esplicito |
| Autenticazione e disponibilità quote confuse | P0 | Modello separato per runtime, account e quote; errori classificati | Non ripete l'accesso per un problema del servizio |
| Snapshot precedente può sembrare una nuova verifica riuscita | P0 | Confermare solo una lettura nuova e valida; separare cache e stato di verifica; invalidare snapshot al cambio account confermato | Evita quote attribuite al collegamento sbagliato |
| Processo di lettura troppo breve per un login umano | P0 | Mantenere il processo durante l'accesso, gestire eventi/cancel e serializzare le richieste con il polling | Il login non viene interrotto dal timeout di lettura o da un refresh |
| Primo avvio invisibile e finestra nascosta su perdita focus | P1 | Apertura automatica del benvenuto; gestione focus specifica durante onboarding/login e ripresa al ritorno dal browser | Non perde la procedura quando passa al browser |
| Scelta lingua non persistente | P1 | Salvare scelta esplicita; altrimenti leggere lingua Windows; applicare immediatamente a UI e tray | La lingua resta corretta dopo il riavvio |
| Lingua iniziale derivata da WebView, non verificata contro Windows | P1 | Lettura limitata della lingua UI Windows dal backend; fallback inglese; verifica su sistema reale | Primo avvio coerente col sistema |
| Stringhe fuori dai dizionari | P1 | Spostare errori, tempi relativi, «Now», interruttori, tooltip e menu nativi nei file esistenti | Esperienza IT/EN completa |
| Documento HTML resta `lang="en"` | P1 | Aggiornare `document.documentElement.lang` al cambio lingua | Pronuncia corretta dei lettori schermo |
| Installer solo inglese | P1 | NSIS English/Italian e selettore iniziale | Installazione comprensibile |
| Avvio con Windows abilitato implicitamente | P1 | Nuova installazione: scelta visibile e applicazione alla conferma; installazioni esistenti: rispettare stato e preferenze | Nessun comportamento inatteso al riavvio |
| Errori poco visibili e senza rimedio | P1 | Messaggio breve nel flusso, azione specifica e riprova | Può risolvere senza assistenza |
| «Settings» nel menu nativo senza handler dedicato | P1 | Collegare la voce alle impostazioni esistenti e localizzarla | Le preferenze sono raggiungibili anche dalla tray |
| Layout fisso e overflow nascosto | P1 | Onboarding con altezza limitata allo spazio utile, scorrimento e focus visibile | Controlli raggiungibili con DPI elevato |
| Identità client comunica versione 0.1.0 | P1 | Usare la versione del pacchetto nelle nuove richieste | Diagnostica di compatibilità attendibile |
| Installer non firmato nelle note di release | P2 | Valutare firma Authenticode in un intervento dedicato | Riduce attrito; la sola localizzazione non elimina SmartScreen |

L'inizializzazione esistente invia i messaggi consecutivamente e non gestisce separatamente un suo errore. Nel servizio esteso si propone di correlare ogni risposta ed esporre gli errori di handshake, mantenendo i limiti di dimensione e la pulizia del processo già presenti.

## Proposta UX minima: tre schermate

1. **Benvenuto.** «MEROA mostra le quote Codex disponibili e quando si ripristinano.» Lingua già applicata e modificabile. Pulsante «Continua».
2. **Collegamento e verifica.** Ricerca automatica; riuso della sessione; se necessario «Accedi con ChatGPT». Stato «Completa l'accesso nel browser», possibilità di annullare e riaprire il browser. Dopo il ritorno, verifica automatica delle quote. Conferma completa solo con dati validi. «Configura più tardi» sempre disponibile, senza dichiarare il collegamento verificato.
3. **Preferenze e conclusione.** Conferma lingua e scelta «Avvia con Windows», inizialmente disattivata per le nuove installazioni. «Apri MEROA» e istruzione breve su icona tray e freccia delle icone nascoste.

Le schermate riutilizzano palette, componenti, tipografia e movimento esistenti. Space Grotesk resta il carattere dei testi e dei valori secondo l'implementazione approvata; Doto è già incluso negli asset. Non si introducono dashboard né passaggi Reserve. Dopo la conclusione torna il popover attuale; nelle impostazioni compare il collegamento per riprendere la configurazione.

Registrare localmente versione/completamento dell'onboarding e preferenze, senza registrare dati dell'account o credenziali. In caso di archiviazione non disponibile, la procedura resta utilizzabile e segnala che la scelta non è stata salvata. Per aggiornamenti di installazioni esistenti, preservare le preferenze e rendere disponibile il nuovo collegamento senza forzare una riconfigurazione completa.

## Stati e azioni previsti

| Scenario | Messaggio/azione proposta |
| --- | --- |
| Codex riconosciuto e autenticato | «Verifica delle quote…» → conferma soltanto al risultato valido |
| Installato senza account | «Collega il tuo account ChatGPT» → «Accedi con ChatGPT» |
| Runtime non trovato | «Codex non è stato trovato» → guida ufficiale verificata, «Ricontrolla», «Configura più tardi» |
| Runtime incompatibile | «Questa versione di Codex non supporta il collegamento» → aggiornamento ufficiale e ricontrollo |
| Sessione non valida | «È necessario accedere di nuovo» → rinnovo gestito da Codex, poi accesso se richiesto |
| Errore di rete confermato | «Impossibile raggiungere Codex. Controlla la connessione e riprova» → «Riprova» |
| Timeout senza causa certa | «La verifica sta impiegando troppo tempo» → «Riprova»; non affermare che Internet è assente |
| Account presente, quote assenti | «Account riconosciuto. Quote non disponibili al momento» → «Riprova», possibilità di continuare |
| Modalità diversa da ChatGPT | Spiegare il requisito delle quote; nessuna sostituzione automatica delle credenziali condivise |
| Login annullato o browser non apribile | Stato recuperabile, nuova apertura e annullamento; nessun falso successo |

## Installer e i18n

NSIS supporta più lingue nello stesso EXE, selezione dalla lingua del sistema e selettore manuale. La documentazione e lo schema della CLI Tauri installata concordano. [Tauri: Windows installer](https://v2.tauri.app/distribute/windows-installer/#internationalization-1).

Configurazione proposta, **non applicata**:

```json
{
  "bundle": {
    "windows": {
      "nsis": {
        "languages": ["English", "Italian"],
        "displayLanguageSelector": true
      }
    }
  }
}
```

English per primo dà il fallback desiderato per le altre lingue, secondo lo schema locale Tauri. Le denominazioni NSIS sono `English` e `Italian`, mentre l'app usa `en` e `it`/locale Windows `it-IT`. Aggiungere `customLanguageFiles` solo per messaggi mancanti o personalizzati, verificando tutte le pagine incluse manutenzione, errori WebView2 e disinstallazione.

La scelta installer è conservata da NSIS separatamente dalle preferenze dell'app: non passa automaticamente a React. Per la V1, l'app parte dalla lingua Windows e dà priorità alla propria scelta manuale persistente; il selettore è disponibile già nel benvenuto. Un collegamento aggiuntivo fra registro installer e app non è necessario ai requisiti minimi.

L'installer attuale richiede Internet per procurare WebView2 quando manca. Mantenere questa impostazione nella versione minima, documentando la condizione; l'installer WebView2 offline è un'opzione separata, più pesante. Le finestre di Windows, SmartScreen e le pagine OpenAI seguono la loro localizzazione e non sono traducibili da MEROA. [Opzioni Windows Tauri](https://v2.tauri.app/distribute/windows-installer/).

## Confini tecnici e di sicurezza

Estendere il provider esistente con stato account/login, correlazione richieste, eventi e comandi Tauri limitati. Separare timeout di lettura e attesa dell'utente. Il processo di login viene riutilizzato per la prima verifica; il polling non deve concorrere con esso. Nessuna necessità di mantenere permanentemente un nuovo server in ascolto di rete.

Aprire soltanto l'indirizzo HTTPS validato restituito dal Codex fidato, nel browser predefinito, tramite un comando backend ristretto. Non costruire URL OAuth, non gestire callback in MEROA, non conservare URL di accesso nei log. Annullare una procedura deve annullare l'operazione pendente, senza disconnettere una sessione esistente.

La proposta conserva il confine attuale: MEROA usa il processo locale ufficiale e non riceve né persiste password o token. L'accesso e il rinnovo possono aggiornare le credenziali **gestite da Codex**: il testo privacy deve distinguerlo chiaramente. Non eseguire logout o cambio account automatici; rendere esplicito l'effetto su altri client quando si richiede un accesso che può cambiare la sessione condivisa. Non introdurre chiamate a conversazioni, prompt o file personali.

La canonicalizzazione dentro una directory nota limita la scoperta, ma non costituisce da sola una verifica crittografica del produttore dell'eseguibile. Qualsiasi nuovo percorso/launcher va validato senza eliminare le protezioni esistenti. Un protocollo o una versione non supportata deve fallire con istruzioni comprensibili.

Distribuire Codex come sidecar o aggiungere un downloader/installatore interno è **fuori dal minimo**: richiede una decisione separata su provenienza, licenze, integrità, aggiornamenti e manutenzione. Non introdurre OAuth diretto, token esterni, account MEROA o backend. Se la sola procedura grafica ufficiale non permette di ottenere un runtime rilevabile su Windows pulito, il requisito «nessuna configurazione tecnica» resta aperto e va risolto prima di dichiarare raggiunto il criterio finale.

## Verifiche effettivamente eseguite

| Verifica | Esito di questa sessione |
| --- | --- |
| `npm test` | 20/20 superati |
| `npm run build` | TypeScript e Vite produzione riusciti |
| `cargo test --locked --offline` | Compilazione Windows e 21 test superati; 3 esclusi |
| Codex locale: versione/help/esportazione schema | Riusciti, con gli avvisi sandbox descritti sopra |
| Ispezione configurazione e script NSIS generato | Confermato installer attuale solo inglese; non eseguito |

I test frontend sono in buona parte controlli statici del sorgente e non provano la fruibilità dell'interfaccia. I test Rust includono normalizzazione, limiti del parser, ciclo del processo, geometria/DPI e logica aggiornamenti. Il test offline relativo agli aggiornamenti riguarda GitHub, non l'assenza rete durante l'autenticazione Codex.

Esclusi: lettura live Codex, matrice visuale tray e richiesta HTTPS live GitHub. Non eseguiti: login/logout, rinnovo sessione reale, modifica lingua Windows, riavvio del sistema, installazione/disinstallazione, nuovo pacchetto NSIS o build release nativa. Nessuna verifica manuale dell'interfaccia Windows è dichiarata superata. Non sono stati modificati sorgenti applicativi, dipendenze o configurazioni; è stato aggiunto questo report e rigenerato l'output frontend della build. Nessun push, release o pubblicazione.

## Piano verificabile dopo approvazione

Per i test manuali usare VM Windows pulite e snapshot ripristinabili; account di prova per sessioni non valide, evitando di disconnettere l'account di lavoro.

| # | Scenario | Procedura e criterio di accettazione | Tipo / stato |
| --- | --- | --- | --- |
| 1 | Installazione Windows italiano | Setup su VM it-IT: IT preselezionato, pagine/errori tradotti, selezione EN disponibile; app inizialmente IT | Manuale Windows, da eseguire |
| 2 | Installazione Windows inglese | Setup su VM EN: EN preselezionato; verificare anche fallback EN su terza lingua | Manuale Windows, da eseguire |
| 3 | Primo avvio autenticato | Codex compatibile con sessione: benvenuto visibile, nessuna richiesta inutile di accesso, nuova risposta quote prima della conferma | Integrazione reale + manuale, da eseguire |
| 4 | Primo avvio senza Codex | VM priva del runtime: stato esplicito, app utilizzabile; seguire la guida senza terminale e verificare che la nuova installazione sia rilevata | Manuale end-to-end, da eseguire |
| 5 | Collegamento ufficiale | Account di prova: apertura browser, accesso, ritorno, risposta quote; provare anche annulla, ritenta e browser non apribile | Integrazione reale + manuale, da eseguire |
| 6 | Sessione scaduta/non valida | Test double per errori + sessione di prova revocata: rinnovo quando possibile, altrimenti nuova autenticazione; nessun falso successo da cache | Simulato e reale, da eseguire |
| 7 | Quote non disponibili | Account presente con payload nullo/parziale, finestre sconosciute e rete indisponibile: messaggi distinti, nessun valore inventato, riprova | Automatico/simulato + rete VM, da eseguire |
| 8 | IT → EN → IT | Cambiare lingua su benvenuto, stati errore e impostazioni; verificare UI, tray, tooltip, testo accessibile e `lang` senza riavvio | Automatico + manuale, da eseguire |
| 9 | Persistenza | Scegliere EN su Windows IT e autostart OFF/ON; riavviare app e poi Windows: scelta conservata, avvio conforme, onboarding non ripetuto se concluso | Automatico + manuale Windows, da eseguire |
| 10 | Disinstallazione/reinstallazione | Provare con/senza cancellazione dati; autostart rimosso alla disinstallazione; preferenze conservate o azzerate coerentemente; credenziali Codex intatte | Manuale Windows, da eseguire |

Lo script NSIS esistente rimuove la voce autostart in disinstallazione e cancella i dati app soltanto su scelta esplicita. Questo è stato ispezionato, non provato con una disinstallazione. La reinstallazione deve considerare anche il caso preferenza salvata «attivo» ma voce Windows rimossa: mostrare lo stato reale senza riattivarla di nascosto.

Aggiungere test comportamentali mirati per transizioni account/quote, concorrenza login-refresh, annullamento, compatibilità, cambio lingua e persistenza. Verificare manualmente tastiera, lettore schermo, DPI 100/125/150/200%, schermi piccoli e passaggio al browser. Il criterio finale richiede il successo del percorso su Windows pulito: i test unitari da soli non lo dimostrano.

## Perimetro da approvare

Implementare il minimo sopra: NSIS IT/EN, lingua Windows con scelta persistente, tre schermate, rilevamento sicuro delle installazioni verificate, accesso ufficiale gestito, verifica fresca delle quote, recupero errori, preferenze esplicite e documentazione aggiornata. Device code, distribuzione automatica del runtime, firma installer e passaggio della lingua installer all'app rimangono miglioramenti separati. Dopo l'approvazione seguono implementazione e validazione locale; nessuna pubblicazione è inclusa.
