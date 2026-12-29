---
title: 'Was beim Kopieren deines LokLM-Kontos mitkommt'
description: 'Der Chat ist da, die Quellenangaben auch. Warum die Suche trotzdem andere Treffer liefern kann und wofür du die Originaldateien noch brauchst.'
lang: 'de'
translationKey: 'rust-copy'
pubDate: 2026-12-29
tags: ['lokale-ki', 'datenschutz', 'architektur']
---

Du öffnest einen alten Chat, klickst auf eine Quelle und liest die vertraute Textstelle. Dann stellst du die Frage noch einmal. Diesmal taucht das Dokument unter den ersten Treffern gar nicht auf. Kann die Kopie deines Kontos trotzdem vollständig sein?

Das lässt sich besser beurteilen, wenn du weißt, was LokLM speichert und was es aus den gespeicherten Texten neu berechnen kann.

Die native Version ist noch nicht veröffentlicht. Der aktuelle Windows-Build läuft nur auf Grafikkarten der RTX-50-Serie. Hier beschreiben wir den Stand der Entwicklung. Du musst an deinem Konto nichts ändern.

## Der Tresor allein reicht nicht

Im verschlüsselten Tresor liegen unter anderem deine Einstellungen, die Liste der Arbeitsbereiche und die Schlüssel, mit denen LokLM sie öffnen kann. Jeder Arbeitsbereich hat eine eigene verschlüsselte Datenbank. Dort liegen zum Beispiel die Textstellen aus importierten Dokumenten und deine gespeicherten Unterhaltungen.

Beim aktuellen Tresorformat v6 verwendet die native Version dieselben Schlüssel und dasselbe Datenbankformat mit SQLCipher wie die Electron-App. Zur Kopie gehören der Tresor **und** die zugehörigen Arbeitsbereiche. Fehlt bei einem eingetragenen Projekt die Datenbank, darf die App an ihrer Stelle keine leere anlegen. Sonst würdest du nach dem Entsperren einen vertrauten Namen sehen, hinter dem plötzlich alle Inhalte fehlen.

## Warum das Original unberührt bleibt

Für die Kopie muss die bisherige App geschlossen sein. Stell dir vor, sie legt währenddessen einen Arbeitsbereich an. Dann könnte die kopierte Liste schon das neue Projekt nennen, obwohl dessen Datenbank in der Kopie noch fehlt.

LokLM schreibt deshalb in ein neues Verzeichnis und prüft die kopierten Dateien anhand ihrer Hashwerte. Es prüft außerdem, ob die Datenbanken zu den Schlüsseln im Tresor passen. Erst danach stellt es die Kopie am Ziel bereit. Ein vorhandenes Ziel wird abgelehnt. Scheitert die Prüfung, ist das ursprüngliche Konto weiterhin in seinem bisherigen Format vorhanden.

## Was du in der Kopie findest

Mit einem v6-Tresor und den passenden Datenbanken bleiben dir Chats samt Quellenangaben, Quizfragen, Ordner, Schlagwörter und die gespeicherten Textstellen erhalten. Auch die Daten aus dem Organizer kommen mit.

Eine verknüpfte PDF-Datei bleibt an ihrem bisherigen Ort. Die Kontokopie ist also kein vollständiges Archiv deiner Dokumente. Verschiebst du das PDF, kannst du die Textstelle aus dem Index noch lesen. Für die [Vorschau der Seite](/blog/loklm-architektur) braucht LokLM die passende Datei.

## Was die Suche neu berechnet

Angenommen, du suchst nach der genauen Bezeichnung einer Pumpe. Das geht über die Volltextsuche der Datenbank. Dann fragst du, wie das Wasser ins Hochbecken gelangt. Um auch ähnlich gemeinte Textstellen zu finden, kann LokLM Texte in Zahlenfolgen umrechnen und miteinander vergleichen.

Für diese Vektoren verwendet Electron LanceDB. Die native Version übernimmt den Index nicht direkt. Sie berechnet die Vektoren aus den gespeicherten Textstellen neu. Dafür muss sie die Originale weder erneut einlesen noch verändern. Nach einer Unterbrechung kann sie beim selben Modell mit den fehlenden Einträgen weitermachen.

Ein anderes Modell oder eine andere Sortierung kann die Reihenfolge der Treffer verändern. Prüfe deshalb zuerst, ob du den alten Chat öffnen und die belegte Stelle lesen kannst. Die Frage noch einmal zu stellen, prüft zusätzlich die neue Suche.

## Grenzen bei älteren Konten

Für die Formate v4 und v5 erfordert die Umwandlung eine ausdrückliche Bestätigung. Bei v5 bleibt die Liste der Arbeitsbereiche erhalten, sofern die passenden separaten Datenbanken vorhanden sind. Bei v4 startet die Liste leer. Aus dem alten Archiv stellt LokLM keine Projekte wieder her. Beide Formate starten mit leeren globalen Einstellungen. Auch Tresordateien über 32 MiB lehnt der aktuelle Build ab. Diese Grenze bezieht sich allein auf die Tresordatei.

Zurück zum [Auftakt der Reihe über Rust](/blog/warum-loklm-rust).
