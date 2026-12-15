# Jobbkartan: vision and basic model
> Status: idea

## In plain words

Jobbkartan is an idea for helping people discover work opportunities they might not otherwise consider. Instead of treating distance or familiar geographic boundaries as the main answer, it would explore which opportunities are actually reachable given a person's circumstances. The intended result is a wider sense of what might be possible.

These are product hopes and hypotheses, not proven outcomes or a list of features already built. The best visual design, data, and calculations are still open questions.

## How it works

### A different way to explore work

Jobbkartan does not have to be a conventional geographic map. It could show possible jobs in relation to a person's starting point and circumstances, for example as:

- A position in a space of opportunities.
- A geographic area or zone.
- A relationship to the person's geographic starting point.
- A combination of geographic and accessibility-related properties.

Direction may still matter: keeping the sense that a workplace is west of a starting point could be useful even if the visual distance does not match real-world distance. London's Underground map is one inspiration because it preserves some geographic orientation while emphasizing connections over exact distances. This is inspiration, not a design decision.

The hoped-for effects are a broader perspective beyond city or municipal boundaries, discovery of workplaces a person had not considered, less uncertainty about what may be reachable, more curiosity about employers and places, and perhaps a sense that a move or a different everyday life is possible. These outcomes still need to be explored and tested.

### Describe areas instead of requiring exact addresses

The basic model should not depend on a person entering an exact address or point. A job seeker could draw an area on a map to describe a geographic starting point or search area. It might be a small area around home, a neighborhood, a whole city, or a larger region. The drawn area describes geographic context; it does not have to reveal the person's exact home location.

An employer could draw an area describing where the organization is located or where work can be done. That could range from a small area around an office to an industrial area, a neighborhood, a city, a broad operating area, or a very large area for an organization that works across many locations. A single basic model could represent both kinds of work: the size and shape of the area describe the geographic circumstances.

A drawn area is an approximation, not an exact truth. It does not mean every point inside is equally relevant or that the organization operates everywhere within it. Other geographic information, data layers, and calculations could refine how the area is interpreted, so people would not need to know every detail the system may eventually need.

### Add context from geographic data

Drawn areas could be combined with data such as buildings, roads and road networks, industrial areas, land use, forests and natural areas, water, commercial areas, public transport, and stops. The system might use these sources to identify relevant points, places, or properties within and between the areas.

What matters could depend on the kind of work: forests for forestry, buildings and construction areas for construction, commercial buildings and shopping areas for retail, or roads and industrial areas for other kinds of work. These need not be absolute rules; properties and weights could influence how the information is interpreted. Which sources and properties to use has not been decided.

### Explore calculations separately from how people describe geography

An initial experiment could start with two drawn areas: one from the job seeker and one from the employer. The system could use geographic information within them, identify candidate points or other relevant properties, calculate a relationship, return data, and let the frontend visualize possible opportunities.

The calculation does not have to reduce each area to one point. It could use several points, properties of the areas, weighted distances, or other relationships. One possible early model is to choose representative points within each area and calculate distances between them; other models can be explored later.

The guiding separation is that the backend calculates and the frontend visualizes. The calculation model should be changeable without changing how people describe their geography. The way someone describes an area does not have to dictate how accessibility is calculated.

### First development goal: draw and adjust areas

The first concrete goal in the concept is a map where someone can navigate to a place, draw an area, adjust or redraw it, and send its geographic description to the system as input for later backend calculations. The same basic interaction could serve both job seekers and employers.

At this stage, the map's main job would be to make areas easy to describe. It would not need to show every data layer used in later calculations; roads, buildings, towns, and other visual references might be enough to help people orient themselves. Different layers could be shown for different tasks.

There is a preference for keeping as much as possible running locally: map display, area drawing and editing, geographic data, geographic calculations, and backend processing. External services can be considered if needed, but local operation is the desired starting point.

### Possible division of responsibilities

The project is built in Rust. As a product concept, the proposed division is:

- **Backend:** receive and manage area descriptions; obtain or use geographic data; identify relevant points and properties; perform geographic calculations; calculate relationships between areas and work opportunities; return results as data.
- **Frontend:** display the map; support geographic navigation and drawing/editing areas; show the areas provided by job seekers and employers; receive and visualize backend results.

The frontend should not need to know how geographic calculations are performed; it should be able to present the data the backend returns. The map is not only a display: it is also a way for people to describe information the system needs.

### Accessibility and future calculations

Geographic relationship is only one part of accessibility. Later calculations might consider travel time, connections and possible routes, transfers, waiting time, how transport fits work schedules, reliability, and individual priorities. Geographic and non-geographic information could be combined.

The system should not automatically label a trip as easy, difficult, good, or bad. It could calculate and present properties without forcing people to accept its judgment of what makes a good trip. People have different circumstances and preferences, so a shared calculation foundation might support different ways to weigh factors and view results.

## Open questions

The concept intentionally leaves these questions unanswered until different approaches can be explored and tested:

- How should Jobbkartan look and work visually?
- Should it resemble a geographic map, a network, or something else?
- How should areas be drawn, adjusted, and represented internally?
- How should geographic areas be interpreted and combined with other data sources?
- Which geographic properties matter for different kinds of work?
- How should jobs and work opportunities be represented?
- Should calculations use points, areas, networks, or other models?
- Which factors should affect calculations, and how should they be weighted?
- Which factors should people be able to adjust, and how should results be shown?
- Which geographic data sources should be used?
- How should transport data be obtained and updated?
- How should uncertain or missing data be handled?
- How much should run locally versus use external services?

## Related

- [Original Swedish source](jobbkartan-source-sv.md)
- [Documentation index](../index.md)
- [Glossary](../glossary.md)