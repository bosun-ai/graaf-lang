package graaf

import (
	"encoding/json"
	"fmt"
	"slices"
)

// Scalar describes a primitive like ScalarU32 or a fixed set of string choices.
// Use Enum("bus", "rail") to allow two values.
type Scalar struct {
	name    string
	choices []string
}

func (s Scalar) empty() bool { return s.name == "" && s.choices == nil }

// Enum describes a string field. The reader checks for empty and duplicate choices
// when it loads the definition.
func Enum(choices ...string) Scalar {
	return Scalar{choices: slices.Clone(list(choices))}
}

// Name returns the primitive name or "enum" for a set of choices.
func (s Scalar) Name() string {
	if s.choices != nil {
		return "enum"
	}
	return s.name
}

// Choices returns an editable copy of the allowed strings, or nil for a primitive.
func (s Scalar) Choices() []string { return slices.Clone(s.choices) }

type stringChoices struct {
	Enum []string `json:"enum"`
}

// MarshalJSON writes the same string or enum object accepted by the Rust schema.
func (s Scalar) MarshalJSON() ([]byte, error) {
	if s.choices == nil {
		return json.Marshal(s.name)
	}
	return json.Marshal(stringChoices{s.choices})
}

// UnmarshalJSON reads a primitive name or a set of choices from a schema.
func (s *Scalar) UnmarshalJSON(input []byte) error {
	var value Scalar
	if len(input) > 0 && input[0] == '"' {
		if err := json.Unmarshal(input, &value.name); err != nil {
			return fmt.Errorf("scalar: %w", err)
		}
	} else {
		var data map[string][]*string
		if err := json.Unmarshal(input, &data); err != nil {
			return fmt.Errorf("scalar: %w", err)
		}
		choices := data["enum"]
		if len(data) != 1 || choices == nil {
			return fmt.Errorf("scalar: expected an enum list")
		}
		value.choices = make([]string, len(choices))
		for i, choice := range choices {
			if choice == nil {
				return fmt.Errorf("scalar.enum[%d]: expected a string", i)
			}
			value.choices[i] = *choice
		}
	}
	if value.empty() {
		return fmt.Errorf("scalar: expected a type name or an enum")
	}
	*s = value
	return nil
}
