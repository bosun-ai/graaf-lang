(comment) @comment
[(string) (block_string)] @string
(number) @number
(boolean) @boolean
(null) @constant.builtin

(graph name: (identifier) @type)
(kind) @type
(declaration type: (identifier) @type)
(node id: (identifier) @variable)
(chain source: (identifier) @variable)
(connection target: (identifier) @variable)
(entry target: (identifier) @variable)
(fact node: (identifier) @variable)
(fact outcome: (identifier) @constant)
(arrow kind: (identifier) @function)
(property name: (identifier) @property)
(declarations name: (identifier) @property)
(declaration name: (identifier) @property)
(field name: (identifier) @property)

(entry "entry" @keyword)
(node "node" @keyword)
(requirement "requires" @keyword)
(metadata "with" @keyword)
["->" "-" "=" "?"] @operator
["{" "}" "[" "]" "(" ")"] @punctuation.bracket
[":" "," "."] @punctuation.delimiter
