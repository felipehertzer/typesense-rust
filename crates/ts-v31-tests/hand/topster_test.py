"""Hand edits of the topster_test draft: the ordering tests ported over the engine's top-k; the group and union
topster internals are n/a (not_applicable.tsv)."""
EDITS = []

def _port(name, body):
    EDITS.append((name, None, "#[test]\nfn " + name + "() {\n" + body.strip("\n") + "\n}\n"))

_INT_DATA = r'''
    // (query_index, key, match_score, primary_attr, secondary_attr)
    let data: [(u16, u64, i64, i64, i64); 14] = [
        (0, 1, 11, 20, 30), (0, 1, 12, 20, 32), (0, 2, 4, 20, 30), (2, 3, 7, 20, 30), (0, 4, 14, 20, 30),
        (1, 5, 9, 20, 30), (1, 5, 10, 20, 32), (1, 5, 9, 20, 30), (0, 6, 6, 20, 30), (2, 7, 6, 22, 30),
        (2, 7, 6, 22, 30), (1, 8, 9, 20, 30), (0, 9, 8, 20, 30), (3, 10, 5, 20, 30),
    ];
'''

_port("MaxIntValues", _INT_DATA + r'''
    let mut topster = Topster::new(5);
    for (_, key, match_score, primary, secondary) in data {
        topster.add(key, [match_score, primary, secondary]);
    }
    topster.sort();
    let ids: Vec<u64> = vec![4, 1, 5, 8, 9];
    for i in 0..topster.size() {
        assert_eq!(ids[i], topster.getKeyAt(i));
        if ids[i] == 1 {
            assert_eq!(12, topster.match_score(i));
        }
        if ids[i] == 5 {
            assert_eq!(10, topster.match_score(i));
        }
    }
''')

_port("StableSorting", r'''
    // the positions of the documents in a top 1000 are the same in a top 250, 500 and 750
    let records: Vec<(u64, i64)> = std::fs::read_to_string(fixture("test/resources/record_values.txt"))
        .unwrap()
        .lines()
        .map(|l| {
            let parts: Vec<&str> = l.split(',').map(str::trim).collect();
            (parts[0].parse::<i64>().unwrap() as u64, parts[1].parse::<i64>().unwrap())
        })
        .collect();
    let mut topster1K = Topster::new(1000);
    for (key, score) in &records {
        topster1K.add(*key, [*score, 0, 0]);
    }
    topster1K.sort();
    let record_ids: Vec<u64> = (0..topster1K.size()).map(|i| topster1K.getKeyAt(i)).collect();
    for size in [250, 500, 750] {
        let mut t = Topster::new(size);
        for (key, score) in &records {
            t.add(*key, [*score, 0, 0]);
        }
        t.sort();
        for i in 0..t.size() {
            assert_eq!(record_ids[i], t.getKeyAt(i));
        }
    }
''')

_port("MaxFloatValues", r'''
    let data: [(u16, u64, i64, f32, i64); 12] = [
        (0, 1, 11, 1.09, 30), (0, 2, 11, -20.0, 30), (2, 3, 11, -20.0, 30), (0, 4, 11, 7.812, 30),
        (0, 4, 11, 7.912, 30), (1, 5, 11, 0.0, 34), (0, 6, 11, -22.0, 30), (2, 7, 11, -22.0, 30),
        (1, 8, 11, -9.998, 30), (1, 8, 11, -9.998, 30), (0, 9, 11, -9.999, 30), (3, 10, 11, -20.0, 30),
    ];
    let mut topster = Topster::new(5);
    for (_, key, match_score, primary, secondary) in data {
        topster.add(key, [match_score, ts_index::float_to_int64(primary), secondary]);
    }
    topster.sort();
    let ids: Vec<u64> = vec![4, 1, 5, 8, 9];
    for i in 0..topster.size() {
        assert_eq!(ids[i], topster.getKeyAt(i));
    }
''')
