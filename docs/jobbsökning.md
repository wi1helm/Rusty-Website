# Jobbkartan – vision och grundmodell

## 1. Syfte

Jobbkartan ska förändra hur människor upptäcker arbetsmöjligheter.

Traditionell jobbsökning utgår ofta från geografiska områden, kommuner, städer, adresser och avstånd. Det påverkar vilka
jobb människor över huvud taget betraktar som möjliga alternativ.

Men geografiskt avstånd är inte samma sak som faktisk tillgänglighet. Och en geografisk position säger inte
nödvändigtvis särskilt mycket om vilka möjligheter som finns i området eller hur de förhåller sig till användarens
förutsättningar.

En arbetsplats flera mil utanför en stad kan vara lika tillgänglig som en arbetsplats inne i centrum. Det kan finnas
förbindelser och resmöjligheter som gör att platser som normalt uppfattas som avlägsna i praktiken är fullt rimliga
alternativ.

Jobbkartan ska därför flytta perspektivet:

**Från var ett jobb ligger till vilka möjligheter som faktiskt finns.**

## 2. Önskade effekter

Jobbkartan ska försöka skapa följande effekter:

- **Förändrat perspektiv:** Användaren ska inte begränsas av kommungränser, städer eller föreställningar om geografiskt
  avstånd.
- **Upptäckta möjligheter:** Arbetsplatser som användaren aldrig hade övervägt ska kunna bli synliga.
- **Minskad osäkerhet:** Det ska bli enklare att förstå vilka arbetsplatser som faktiskt kan vara möjliga att nå.
- **Nyfikenhet:** Användaren ska vilja utforska arbetsgivare, platser och möjligheter som tidigare inte funnits med i
  tanken.
- **Ett större möjlighetsrum:** Användaren kanske upptäcker arbetsplatser som gör att en flytt, en annan vardag eller
  ett nytt geografiskt område känns tänkbart.

Detta är önskade produkteffekter och hypoteser. Vi vet ännu inte exakt vilka funktioner, beräkningar eller
visualiseringar som bäst skapar dem.

## 3. Vad är Jobbkartan?

Jobbkartan är inte nödvändigtvis en traditionell geografisk karta.

Den ska visualisera möjliga jobb i relation till användarens utgångspunkt och förutsättningar.

Ett jobb behöver inte representeras av en exakt geografisk nål. Det kan exempelvis representeras av:

- En position i ett möjlighetsrum.
- Ett geografiskt område eller en zon.
- En relation till användarens geografiska utgångspunkt.
- En kombination av geografiska och tillgänglighetsbaserade egenskaper.

Geografisk riktning kan fortfarande vara relevant. Om en arbetsplats ligger västerut kan det vara värdefullt att behålla
den orienteringen, även om den visuella distansen inte motsvarar det verkliga avståndet.

En inspiration är Londons tunnelbanekarta: den bevarar viss geografisk orientering men prioriterar nätverket och
möjligheten att förstå förbindelser framför exakta avstånd.

Det är dock bara en inspirationskälla, inte ett bestämt designbeslut.

## 4. Grundmodell – geografiska områden som indata

Jobbkartans grundmodell ska inte vara beroende av att användaren anger en exakt adress eller geografisk punkt.

I stället ska geografiska områden kunna beskrivas genom att användaren ritar dem direkt på en karta.

Det gäller både arbetssökande och arbetsgivare.

### Användarens område

Användaren ritar ett område som beskriver sin geografiska utgångspunkt eller det område som ska användas i sökningen.

Det behöver inte vara en exakt position.

Det kan exempelvis vara:

- Ett litet område runt bostaden.
- Ett kvarter eller en stadsdel.
- En hel stad.
- En större region.

Användaren behöver alltså inte ange var hen bor exakt. Området är en beskrivning av ett geografiskt sammanhang, inte
nödvändigtvis en exakt uppgift om bostadens position.

### Arbetsgivarens område

Arbetsgivaren kan på motsvarande sätt rita ett område som beskriver var företaget finns eller var arbetet kan utföras.

Även här kan området vara stort eller litet.

Exempelvis:

- Ett litet område runt en kontorsbyggnad.
- Ett industriområde.
- En stadsdel.
- En stad.
- Ett större verksamhetsområde.
- Ett mycket stort område för verksamheter som arbetar på flera platser.

Det behöver inte finnas olika grundmodeller för olika typer av arbete. Ett kontor kan representeras av ett litet område
och en verksamhet med ett stort arbetsområde av ett större område.

**Storleken och formen på området beskriver geografiska förutsättningar.**

### Områden är beskrivningar, inte exakta sanningar

Ett ritat område behöver inte betyda att alla platser inom området är lika relevanta eller att verksamheten faktiskt
bedrivs överallt där.

Området är en ungefärlig beskrivning som systemet kan använda tillsammans med annan geografisk information.

Det ger utrymme för att låta andra datakällor, geografiska lager och beräkningar förfina tolkningen.

Användaren behöver alltså inte själv känna till eller ange alla detaljer som systemet senare kan behöva.

## 5. Geografiska data och härledda möjligheter

De ritade områdena kan kombineras med geografiska datakällor.

Exempel på information som skulle kunna användas:

- Byggnader.
- Vägar och vägnät.
- Industriområden.
- Markanvändning.
- Skog och naturmark.
- Vattenområden.
- Handelsområden.
- Kollektivtrafik och hållplatser.

Genom att kombinera användarens och arbetsgivarens områden med sådan information kan systemet identifiera geografiska
punkter, platser eller områden som är relevanta för den aktuella beräkningen.

Vilka geografiska egenskaper som är relevanta kan bero på vilken typ av arbete det handlar om.

Exempelvis kan:

- Skogsområden vara relevanta för skogsarbete.
- Byggnader och byggområden vara relevanta för byggarbete.
- Kommersiella byggnader och handelsområden vara relevanta för butiksarbete.
- Vägar och industriområden vara relevanta för andra typer av verksamheter.

Det behöver inte handla om absoluta regler. Det kan snarare vara olika egenskaper och vikter som påverkar hur geografisk
information tolkas.

På så sätt behöver systemet inte förlita sig på att användaren eller arbetsgivaren anger en exakt geografisk position.
Systemet kan använda flera informationskällor för att skapa en mer användbar geografisk beskrivning.

Det är ännu inte bestämt exakt hur detta ska fungera eller vilka datakällor som ska användas.

## 6. Beräkningsmodell – från områden till relationer

Den första tekniska modellen behöver inte försöka lösa all faktisk tillgänglighet.

Ett första experiment kan utgå från två ritade områden:

1. Användaren ritar sitt geografiska område.
2. Arbetsgivaren ritar sitt geografiska område.
3. Systemet hämtar eller använder geografisk information inom områdena.
4. Systemet identifierar möjliga geografiska punkter eller andra relevanta egenskaper.
5. Systemet beräknar relationen mellan områdena.
6. Resultatet skickas tillbaka som data.
7. Frontend använder resultatet för att visualisera möjligheterna.

Det är inte bestämt att beräkningen måste utgå från en enda punkt per område. Det kan exempelvis handla om flera
punkter, områdenas egenskaper, viktade avstånd eller andra relationer.

En möjlig första modell är att skapa representativa punkter inom respektive område och beräkna avstånd mellan dem. Andra
modeller kan undersökas senare.

**Grundprincipen är att backend beräknar och frontend visualiserar.**

Beräkningsmodellen ska kunna förändras utan att användarens sätt att beskriva geografiska områden behöver förändras.

Det är en viktig separation: hur användaren beskriver sin geografi behöver inte bestämma hur systemet senare beräknar
tillgänglighet.

## 7. Första utvecklingsmålet – rita geografiska områden

Det första konkreta målet är att kunna visa en karta där användaren kan rita och justera ett geografiskt område.

Exempel:

- Användaren öppnar kartan.
- Användaren navigerar till ett geografiskt område.
- Användaren ritar ett område på kartan.
- Området kan justeras och ritas om.
- Systemet tar emot områdets geografiska beskrivning.
- Området kan användas som indata till backendens beräkningar.

Samma grundläggande funktion kan användas för både arbetssökande och arbetsgivare.

Kartans roll i detta steg är framför allt att göra det enkelt att beskriva geografiska områden.

Den behöver inte visa all geografisk information som senare kan användas i beräkningarna. Det kan exempelvis räcka med
vägar, byggnader, orter och andra visuella referenser som hjälper användaren att orientera sig.

Olika lager kan senare visas beroende på vad användaren gör.

Ambitionen är fortfarande att så mycket som möjligt ska kunna fungera lokalt på den egna datorn:

- Kartvisning.
- Ritning och hantering av områden.
- Geografiska datakällor.
- Geografiska beräkningar.
- Backend och databehandling.

Externa tjänster kan undersökas om det behövs, men lokal drift är en önskad utgångspunkt.

## 8. Teknik och ansvar

Projektet byggs i Rust.

Den tänkta ansvarsfördelningen är:

### Backend (Rust)

- Tar emot geografiska områden.
- Hanterar områdenas geografiska beskrivningar.
- Hämtar eller använder geografiska datakällor.
- Identifierar relevanta geografiska punkter och egenskaper.
- Utför geografiska beräkningar.
- Beräknar relationer mellan områden och arbetsmöjligheter.
- Returnerar resultat som data.

### Frontend

- Visar kartan.
- Låter användaren navigera geografiskt.
- Låter användaren rita och justera områden.
- Visar de områden som användaren och arbetsgivaren har angett.
- Tar emot och visualiserar resultat från backend.

Frontend ska inte behöva känna till hur de geografiska beräkningarna görs. Den ska kunna presentera den data som backend
skickar tillbaka.

Samtidigt behöver kartan inte vara en passiv visningsyta. Den är också ett sätt för användaren att beskriva information
som systemet behöver.

## 9. Tillgänglighet och framtida beräkning

Den geografiska relationen mellan användaren och arbetsplatsen är bara en del av problemet.

Systemet kan senare behöva ta hänsyn till flera faktorer, exempelvis:

- Restid.
- Förbindelser och möjliga rutter.
- Antal byten.
- Väntetid.
- Arbetstider och hur väl resmöjligheterna passar dem.
- Tillförlitlighet.
- Individuella prioriteringar.

Det kan också bli aktuellt att kombinera flera olika geografiska och icke-geografiska informationskällor.

Vi vill inte automatiskt beskriva en resa som enkel, svår, bra eller dålig. Systemet kan beräkna och presentera
egenskaper, men användaren ska inte behöva acceptera systemets värdering av vad som är en bra resa.

Olika människor har olika förutsättningar och preferenser.

Det kan därför finnas en gemensam beräkningsgrund men flera sätt att väga faktorerna och visualisera resultaten.

## 10. Öppna frågor – ännu inte beslutade

Vi har ännu inte bestämt:

- Hur Jobbkartan rent visuellt ska fungera.
- Om den ska likna en geografisk karta, ett nätverk eller något helt annat.
- Hur områden ska ritas, justeras och representeras internt.
- Hur geografiska områden ska tolkas och kombineras med andra datakällor.
- Vilka geografiska egenskaper som är relevanta för olika typer av arbete.
- Hur jobb och arbetsmöjligheter ska representeras.
- Om beräkningarna ska utgå från punkter, områden, nätverk eller andra modeller.
- Vilka faktorer som ska påverka beräkningen.
- Hur faktorerna ska viktas.
- Vilka faktorer användaren ska kunna påverka.
- Hur faktorerna ska visas för användaren.
- Vilka geografiska datakällor som ska användas.
- Hur transportdata ska hämtas och uppdateras.
- Hur osäkra eller saknade data ska hanteras.
- Hur mycket av systemet som ska köras lokalt respektive använda externa tjänster.

Det är viktigt att dessa frågor förblir öppna tills vi har utforskat konceptet och testat olika lösningar.

## 11. Grundprincip

Jobbkartan ska inte bara hjälpa användaren att hitta jobb på platser som hen redan betraktar som möjliga.

Den ska hjälpa användaren att upptäcka att fler platser, arbetsgivare och arbetsmöjligheter faktiskt kan vara relevanta
än vad hen tidigare trott.

Användaren ska inte behöva känna till exakta adresser, koordinater eller geografiska detaljer för att kunna beskriva
sina förutsättningar.

Systemet ska kunna kombinera användarens beskrivning med annan information och själv härleda sådant som behövs för att
skapa en användbar bild av möjligheterna.

**Målet är att utöka människors upplevda möjlighetsrum.**