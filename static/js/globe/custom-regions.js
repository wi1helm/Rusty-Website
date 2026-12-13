// Handskrivna regioner. Körs en gång när världen laddats, ovanpå de genererade filerna.
// Lägg till nya regioner här, i ordning så att föräldern finns före barnen.
//
// Exempel med koordinater (skapar nya punkter):
//
//   tree.addRegionFromGeometry(
//     { id: 'test', name: 'Test', parent: 'jorden' },
//     { type: 'Polygon', coordinates: [[[10, 55], [20, 55], [15, 65], [10, 55]]] },
//   );
//
// Exempel som ett barn till ovanstående:
//
//   tree.addRegionFromGeometry({ id: 'test-norr', name: 'Test norr', parent: 'test' }, { ... });

export function addCustomRegions(tree) {
    // inga egna regioner ännu
}