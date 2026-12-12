# Jobbkartan – vision och grundmodell

## 1. Syfte

Jobbkartan ska förändra hur människor upptäcker arbetsmöjligheter.

Traditionell jobbsökning utgår ofta från geografiska områden, kommuner, städer och avstånd. Det påverkar vilka jobb
människor över huvud taget betraktar som möjliga alternativ.

Men geografiskt avstånd är inte samma sak som faktisk tillgänglighet.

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

Detta är önskade produkteffekter och hypoteser. Vi vet ännu inte exakt vilka funktioner eller visualiseringar som bäst
skapar dem.

## 3. Vad är Jobbkartan?

Jobbkartan är inte nödvändigtvis en traditionell geografisk karta.

Den ska visualisera möjliga jobb i relation till användarens utgångspunkt och förutsättningar.

Ett jobb behöver inte representeras av en exakt geografisk nål. Det skulle exempelvis kunna representeras av:

- En position i ett möjlighetsrum.
- Ett område eller en zon.
- En relation till användarens utgångspunkt.
- En kombination av geografiska och tillgänglighetsbaserade egenskaper.

Geografisk riktning kan fortfarande vara relevant. Om en arbetsplats ligger västerut kan det vara värdefullt att behålla
den orienteringen, även om den visuella distansen inte motsvarar det verkliga avståndet.

En inspiration är Londons tunnelbanekarta: den bevarar viss geografisk orientering men prioriterar nätverket och
möjligheten att förstå förbindelser framför exakta avstånd.

Det är dock bara en inspirationskälla, inte ett bestämt designbeslut.

## 4. Grundmodell – från adress till karta

Den första tekniska modellen är avsiktligt enkel.

Systemet ska kunna ta emot en startadress och ett antal destinationsadresser. Dessa omvandlas till geografiska punkter.
Därefter beräknas relationen mellan startpunkten och respektive destination.

Grundflödet:

1. Användaren anger en startadress.
2. Användaren anger eller väljer ett antal destinationsadresser.
3. Adresserna omvandlas till geografiska koordinater genom geokodning.
4. Systemet beräknar avstånd eller andra värden mellan startpunkten och destinationerna.
5. Resultatet skickas tillbaka som data.
6. Kartan tar emot resultatet och visualiserar det.

**Grundprincipen är att backend beräknar och frontend visualiserar.**

Det är värdena som beräknas mellan platserna som ska ligga till grund för kartans visualisering.

Den första modellen behöver inte vara den slutliga modellen. Beräkningen ska kunna utvecklas när vi börjar undersöka
faktisk tillgänglighet, restider och transportmöjligheter.

## 5. Första utvecklingsmålet – lokal adressökning

Det första konkreta målet är att kunna skriva in en adress och få förslag medan man skriver.

Exempel:

- Användaren börjar skriva en adress.
- Systemet söker efter matchande adresser.
- Förslag visas i en autocomplete-lista.
- Användaren väljer en adress.
- Den valda adressen kan senare geokodas till koordinater.

Detta blir den första fungerande delen av Jobbkartan.

Ambitionen är att så mycket som möjligt ska fungera lokalt på den egna datorn:

- Adressökning.
- Adressdata.
- Geokodning.
- Avståndsberäkning.
- Backend och databehandling.

Externa tjänster kan undersökas om det behövs, men lokal drift är en önskad utgångspunkt.

## 6. Teknik och ansvar

Projektet byggs i Rust.

Den tänkta ansvarsfördelningen är:

**Backend (Rust)**

- Tar emot sökningar.
- Hanterar adressökning och autocomplete.
- Omvandlar adresser till koordinater.
- Beräknar avstånd och andra värden.
- Returnerar resultat som data.

**Frontend**

- Tar emot resultatet.
- Visar adressförslag.
- Låter användaren välja startpunkt och destinationer.
- Visualiserar resultatet.

Frontend ska inte behöva känna till hur beräkningarna görs. Den ska kunna presentera den data som backend skickar
tillbaka.

## 7. Tillgänglighet och framtida beräkning

Systemet kan senare behöva ta hänsyn till flera faktorer, exempelvis:

- Restid.
- Förbindelser och möjliga rutter.
- Antal byten.
- Väntetid.
- Arbetstider och hur väl resmöjligheterna passar dem.
- Tillförlitlighet.
- Individuella prioriteringar.

Vi vill inte automatiskt beskriva en resa som enkel, svår, bra eller dålig. Systemet kan beräkna och presentera
egenskaper, men användaren ska inte behöva acceptera systemets värdering av vad som är en bra resa.

Olika människor har olika förutsättningar och preferenser.

Det kan därför finnas en gemensam beräkningsgrund men flera sätt att väga faktorerna och visualisera resultaten.

## 8. Öppna frågor – ännu inte beslutade

Vi har ännu inte bestämt:

- Hur Jobbkartan rent visuellt ska fungera.
- Om den ska likna en geografisk karta, ett nätverk eller något helt annat.
- Hur jobb ska placeras och om de ska representeras som punkter eller områden.
- Vilka faktorer som ska påverka beräkningen.
- Hur faktorerna ska viktas.
- Vilka faktorer användaren ska kunna påverka.
- Hur faktorerna ska visas för användaren.
- Vilka adressdata och geokodningslösningar som ska användas.
- Hur transportdata ska hämtas och uppdateras.
- Hur osäkra eller saknade data ska hanteras.

Det är viktigt att dessa frågor förblir öppna tills vi har utforskat konceptet och testat olika lösningar.

## 9. Grundprincip

Jobbkartan ska inte bara hjälpa användaren att hitta jobb på platser som hen redan betraktar som möjliga.

Den ska hjälpa användaren att upptäcka att fler platser, arbetsgivare och arbetsmöjligheter faktiskt kan vara relevanta
än vad hen tidigare trott.

**Målet är att utöka människors upplevda möjlighetsrum.**