package graaf

import (
	"bytes"
	"encoding/json"
	"fmt"
)

// NodeKind's zero value is Node. Set Data to a JSON value to construct Data(value).
type NodeKind struct{ Data json.RawMessage }

func (k NodeKind) MarshalJSON() ([]byte, error) {
	if k.Data == nil {
		return []byte("\"Node\""), nil
	}
	type payload NodeKind
	return json.Marshal(payload(k))
}

func (k *NodeKind) UnmarshalJSON(input []byte) error {
	if bytes.Equal(input, []byte("\"Node\"")) {
		k.Data = nil
		return nil
	}
	type payload NodeKind
	var value payload
	if err := json.Unmarshal(input, &value); err != nil {
		return fmt.Errorf("kind: %w", err)
	}
	if value.Data == nil {
		return fmt.Errorf("kind: expected Node or Data")
	}
	*k = NodeKind(value)
	return nil
}

func (e *Error) Error() string {
	return fmt.Sprintf("%s: %s: %s", e.Document, e.Path, e.Message)
}

// Segment is one literal key or list index in a field path. Use Key or Index.
type Segment struct{ value any }

// Key keeps dots and brackets in a field name literal.
func Key(name string) Segment { return Segment{name} }

// Index selects a zero-based list member.
func Index(position int) Segment { return Segment{position} }

// MarshalJSON preserves the difference between the string "0" and position 0.
func (p Segment) MarshalJSON() ([]byte, error) {
	if p.value == nil {
		return nil, fmt.Errorf("path: use Key or Index")
	}
	return json.Marshal(p.value)
}
