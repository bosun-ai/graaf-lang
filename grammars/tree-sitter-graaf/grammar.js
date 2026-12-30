// The Rust schema owns names and endpoint rules. This grammar only identifies
// their positions, including while a graph is being edited.
const rows = item => repeat(seq(item, optional(',')));
const list = item => seq(item, repeat(seq(',', item)), optional(','));

module.exports = grammar({
  name: 'graaf',
  extras: $ => [/\s/, $.comment],
  word: $ => $._word,
  externals: $ => [$.block_string],
  conflicts: $ => [[$.entry, $.identifier], [$.node], [$.declaration]],

  rules: {
    graph: $ => seq(field('name', $.identifier), '{', rows(choice(
      $.entry, $.node, $.chain, $.declarations, $.property,
    )), '}'),
    comment: _ => token(seq('//', /.*/)),
    // A dash may end an ID, but the longest match wins for the arrowhead.
    _word: _ => /[a-zA-Z_][a-zA-Z0-9_]*(-+[a-zA-Z0-9_]+)*/,
    // Only the surrounding statement tells whether a word is an ID.
    identifier: $ => seq(
      choice($._word, 'entry', 'node', 'requires', 'with'),
      repeat(token.immediate('-')),
    ),
    entry: $ => seq('entry', ':', field('target', $.identifier)),
    node: $ => seq(
      optional('node'), field('id', $.identifier), ':', field('kind', $.kind),
      optional($.argument), optional($.record), optional($.requirement), optional($.metadata),
    ),
    kind: _ => seq(/[A-Z][a-zA-Z0-9_]*(-+[a-zA-Z0-9_]+)*/, repeat(token.immediate('-'))),
    requirement: $ => seq('requires', choice($.fact, seq('[', list($.fact), ']'))),
    fact: $ => seq(field('node', $.identifier), '.', field('outcome', $.identifier)),
    metadata: $ => seq('with', $.record),
    chain: $ => seq(field('source', $.identifier), repeat1($.connection)),
    connection: $ => seq($.arrow, field('target', $.identifier), optional($.record)),
    arrow: $ => seq(optional(choice(
      seq('-', field('kind', $.identifier), optional(choice($.record, $.argument))),
      seq('.', field('kind', $.identifier)),
    )), '->'),
    argument: $ => seq('(', $._value, ')'),
    declarations: $ => seq(field('name', $.identifier), '{', rows($.declaration), '}'),
    declaration: $ => seq(
      field('name', $._key), ':', field('type', $.identifier),
      optional(choice('?', seq('=', $._value))), optional($.metadata),
    ),
    property: $ => seq(field('name', $.identifier), ':', $._value),
    _key: $ => choice($.identifier, $.string, $.block_string),
    field: $ => seq(field('name', $._key), ':', $._value),
    record: $ => seq('{', rows($.field), '}'),
    list: $ => seq('[', optional(list($._value)), ']'),
    _value: $ => choice($.record, $.list, $.string, $.block_string, $.number, $.boolean, $.null),
    string: _ => /"([^"\\\x00-\x1f]|\\(["\\\/bfnrt]|u[0-9A-Fa-f]{4}))*"/,
    number: _ => /-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?/,
    boolean: _ => choice('true', 'false'),
    null: _ => 'null',
  },
});
