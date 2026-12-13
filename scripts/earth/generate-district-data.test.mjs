import assert from 'node:assert/strict';
import test from 'node:test';
import {landscapeDataFromFeatures, landscapeForDistrictCode} from './generate-district-data.mjs';

test('dissolverade landskapsgeometrier blir en region per landskap utan distriktshål', () => {
    const {points, regions} = landscapeDataFromFeatures([
        {
            properties: {code: '101'},
            geometry: {
                type: 'MultiPolygon',
                coordinates: [
                    [[[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]],
                    [[[2, 0], [3, 0], [3, 1], [2, 1], [2, 0]]],
                ],
            },
        },
        {
            properties: {code: '102'},
            geometry: {
                type: 'Polygon',
                coordinates: [[[4, 0], [5, 0], [5, 1], [4, 1], [4, 0]]],
            },
        },
    ]);

    assert.deepEqual(Object.keys(regions), ['landskap-101', 'landskap-102']);
    assert.equal(regions['landskap-101'].name, 'Skåne');
    assert.equal(regions['landskap-101'].code, 101);
    assert.equal(regions['landskap-101'].rings.length, 2);
    assert.equal(regions['landskap-101'].parent, 'jorden');
    assert.equal(regions['landskap-102'].name, 'Blekinge');
    assert.equal(regions['landskap-102'].rings.length, 1);
    assert.equal(points.length, 12);
});

test('landskapsgeometrier med dubbletter eller felaktiga koder avvisas', () => {
    const feature = {
        properties: {code: '101'},
        geometry: {type: 'Polygon', coordinates: [[[0, 0], [1, 0], [1, 1], [0, 1]]]},
    };

    assert.throws(() => landscapeDataFromFeatures([feature, feature]), /Dubblerad landskapsgeometri/);
    assert.throws(() => landscapeDataFromFeatures([{...feature, properties: {code: '999'}}]), /Okänd landskapskod/);
});

test('landskapskoder utanför den kända svenska indelningen ger ett tydligt fel', () => {
    assert.deepEqual(landscapeForDistrictCode('101065'), {id: 'landskap-101', name: 'Skåne', code: 101});
    assert.throws(() => landscapeForDistrictCode(999001), /Okänd landskapskod/);
});

test('landskapsnamnen följer SCB:s officiella kodtabell', () => {
    assert.equal(landscapeForDistrictCode(103001).name, 'Öland');
    assert.equal(landscapeForDistrictCode(104001).name, 'Halland');
    assert.equal(landscapeForDistrictCode(213001).name, 'Värmland');
    assert.equal(landscapeForDistrictCode(215001).name, 'Uppland');
    assert.equal(landscapeForDistrictCode(319001).name, 'Härjedalen');
    assert.equal(landscapeForDistrictCode(320001).name, 'Medelpad');
    assert.equal(landscapeForDistrictCode(324001).name, 'Lappland');
    assert.equal(landscapeForDistrictCode(325001).name, 'Norrbotten');
});