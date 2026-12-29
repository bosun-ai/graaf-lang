package graaf

import (
	"encoding/json"
	"fmt"
)

// Requirements lists every result needed on arrival. A single result uses
// the scalar spelling when serialized, just as it does in Rust.
type Requirements []Requirement

// MarshalJSON serializes one requirement or a nonempty conjunction.
func (r Requirements) MarshalJSON() ([]byte, error) {
	switch len(r) {
	case 0:
		return nil, fmt.Errorf("requires: expected at least one fact")
	case 1:
		return json.Marshal(r[0])
	default:
		return json.Marshal([]Requirement(r))
	}
}

// UnmarshalJSON accepts either form without changing the order of the facts.
func (r *Requirements) UnmarshalJSON(data []byte) error {
	var values []Requirement
	if len(data) > 0 && data[0] == '"' {
		values = make([]Requirement, 1)
		if err := json.Unmarshal(data, &values[0]); err != nil {
			return fmt.Errorf("requires: %w", err)
		}
	} else if err := json.Unmarshal(data, &values); err != nil {
		return fmt.Errorf("requires: %w", err)
	}
	if len(values) == 0 {
		return fmt.Errorf("requires: expected at least one fact")
	}
	*r = values
	return nil
}
