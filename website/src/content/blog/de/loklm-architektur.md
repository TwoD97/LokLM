---
title: 'Wie LokLM die richtige PDF-Seite öffnet'
description: 'Vom Klick in der Oberfläche bis zum PDF-Prozess. So teilen sich WebAssembly, Tauri und der Rust-Kern die Arbeit in der nativen Version.'
lang: 'de'
translationKey: 'rust-architecture'
pubDate: 2026-12-29
tags: ['lokale-ki', 'architektur', 'pdf']
---

Für eine Quellenangabe brauchen wir oft nur einen Satz. Um ihn so zu zeigen, wie er im PDF steht, müssen wir die Seite mit Schriften, Bildern und Layout aufbauen. Das kann schiefgehen, obwohl der Satz längst im Arbeitsbereich liegt.

Deshalb kann die native Version von LokLM dir die gespeicherte Textstelle auch dann zeigen, wenn das Rendern der Seite scheitert. Auf dem Weg dorthin gibt es mehrere Stellen, an denen die App eine Vorschau ablehnen kann.

## Was das Fenster anfordert

Die Oberfläche schreiben wir in Rust mit Leptos. Sie läuft als WebAssembly im Webview des Tauri-Fensters. Wenn du eine Quelle öffnest, schickt sie unter anderem die Kennungen für Dokument und Textstelle, die erwartete Fassung und die Seitenzahl an die Desktop-App.

Den Dateipfad schlägt die App im Arbeitsbereich nach. Das ist wichtig. Die Berechtigung, eine Textstelle zu lesen, soll nur für das zugehörige Dokument gelten.

## Wenn die Datei noch genauso heißt

Der Rust-Kern liefert den Stand des Dokuments aus der Datenbank. Die Desktop-App vergleicht ihn mit der Anfrage. Dann liest sie die lokale Datei und prüft deren Inhalt anhand des gespeicherten Hashwerts. Hast du das PDF überschrieben, kann der Vergleich hier scheitern.

Stimmt alles, bekommt der PDF-Prozess genau die geprüften Bytes. Er muss die Datei nicht noch einmal unter demselben Namen öffnen. Tauscht jemand sie in der Zwischenzeit aus, rendert er immer noch den geprüften Inhalt.

## Wofür eigene Prozesse gut sind

Die Vorschau nutzt PDF.js. Unter Windows begrenzt die App den Speicher für den Prozess. Kann sie die Grenze nicht setzen, bricht sie die Vorschau ab. Für die Transkription gibt es einen eigenen Ablauf. FFmpeg dekodiert die Aufnahme. Ein separater Prozess nutzt Whisper für die Sprache und kann die Sprecher unterscheiden.

Diese Aufteilung kostet Arbeit beim Ausliefern. Zum Paket gehören weiterhin die Schriften für die PDF-Anzeige und die Bibliotheken für die Spracherkennung.

## Wenn eine Seite zu viel Speicher braucht

Für die PDF-Vorschau gilt unter Windows eine Grenze von 768 MiB. Bei der Texterkennung im PDF sind es 1.536 MiB. Beides sind gesetzte Obergrenzen. Wie viel Speicher eine bestimmte Seite tatsächlich braucht, kannst du daran nicht ablesen.

Daneben hat die Vorschau ein Zeitlimit von 15 Sekunden. Warum beides? Das Rendern einer Seite kann lange dauern, obwohl es wenig Speicher braucht. Umgekehrt kann eine große Grafik schon kurz nach dem Start viel Speicher beanspruchen. Das Zeitlimit allein würde dann zu spät greifen.

Für dich ist der Unterschied vor allem bei der Fehlersuche interessant. Wenn du eine Textstelle lesen kannst, aber das Seitenbild fehlt, lohnt es sich, die verknüpfte Datei anzusehen. Gibt es sie noch? Hast du sie seit dem Import neu gespeichert? Auch bei unverändertem Text kann sich dabei der Hashwert ändern.

## Und das Sprachmodell?

Für lokale Antworten ruft Rust llama.cpp mit CUDA auf. Zum Öffnen der Quelle muss das Modell keine neue Antwort erzeugen. Vor der Rückgabe der Vorschau prüft die App noch einmal, ob die Sitzung gültig ist. Hast du LokLM während des Ladens gesperrt, verwirft die App das Ergebnis.

Die native Version ist unveröffentlicht. Der aktuelle Windows-Build läuft nur auf Grafikkarten der RTX-50-Serie. Wie wir ihn mit Electron vergleichen, liest du im [nächsten Beitrag](/blog/loklm-im-vergleich).
