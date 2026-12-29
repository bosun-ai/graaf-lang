package graaf

import (
	"encoding/json"
	"fmt"
)

// A node carries either the original scalar or a nonempty conjunction.
// Keeping the two Go fields separate preserves the existing string API.
type nodeFields Node

func (n Node) MarshalJSON() ([]byte, error) {
	if n.RequiresAll == nil {
		return json.Marshal(nodeFields(n))
	}
	if n.Requires != "" || len(n.RequiresAll) == 0 {
		return nil, fmt.Errorf("requires: supply either a scalar or a nonempty list")
	}
	return json.Marshal(struct {
		nodeFields
		All []string `json:"requires"`
	}{nodeFields(n), n.RequiresAll})
}

func (n *Node) UnmarshalJSON(data []byte) error {
	var wire struct {
		nodeFields
		Facts json.RawMessage `json:"requires"`
	}
	if err := json.Unmarshal(data, &wire); err != nil {
		return err
	}
	value := Node(wire.nodeFields)
	if len(wire.Facts) > 0 {
		if wire.Facts[0] == '[' {
			if err := json.Unmarshal(wire.Facts, &value.RequiresAll); err != nil {
				return fmt.Errorf("requires: %w", err)
			}
			if len(value.RequiresAll) == 0 {
				return fmt.Errorf("requires: expected at least one fact")
			}
		} else if err := json.Unmarshal(wire.Facts, &value.Requires); err != nil {
			return fmt.Errorf("requires: %w", err)
		}
	}
	*n = value
	return nil
}
