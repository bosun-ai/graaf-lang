(node) @class.outer
(node (record) @class.inner)
(node (argument) @class.inner)
(chain) @statement.outer
(connection) @statement.inner
[(field) (declaration) (property)] @assignment.outer
(field name: (_) @assignment.lhs (_) @assignment.rhs)
(comment) @comment.outer
