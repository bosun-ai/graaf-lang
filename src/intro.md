Graaf is a typed language for writing and checking graphs in plain text.

A **graph** shows how things connect, from steps in a workflow to calls between functions.
In `start -> review -> ship`, the steps are **nodes** and the arrows are **edges**.

Tell Graaf that every path from `start` to `ship` must go through `review`.
If an agent adds `start -> ship`, Graaf shows you the shortcut before you run
the workflow.
