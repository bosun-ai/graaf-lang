package graaf

import (
	"bytes"
	"encoding/json"
	"fmt"
)

// Graph keeps declaration and edge order. Meta and Data preserve JSON numbers.
type Graph struct {
	Entry string                     `json:"entry,omitempty"`
	Nodes []Node                     `json:"nodes"`
	Edges []Edge                     `json:"edges"`
	Meta  map[string]json.RawMessage `json:"meta,omitempty"`
}

type Node struct {
	ID          string                     `json:"id"`
	Kind        Kind                       `json:"kind"`
	Requires    string                     `json:"requires,omitempty"`
	RequiresAll []string                   `json:"-"`
	Label       *string                    `json:"label,omitempty"`
	Meta        map[string]json.RawMessage `json:"meta,omitempty"`
}

// Kind's zero value is Node. Set Data to a JSON value to construct Data(value).
type Kind struct{ Data json.RawMessage }

func (k Kind) MarshalJSON() ([]byte, error) {
	if k.Data == nil {
		return []byte("\"Node\""), nil
	}
	type payload Kind
	return json.Marshal(payload(k))
}

func (k *Kind) UnmarshalJSON(input []byte) error {
	if bytes.Equal(input, []byte("\"Node\"")) {
		k.Data = nil
		return nil
	}
	type payload Kind
	var value payload
	if err := json.Unmarshal(input, &value); err != nil {
		return fmt.Errorf("kind: %w", err)
	}
	if value.Data == nil {
		return fmt.Errorf("kind: expected Node or Data")
	}
	*k = Kind(value)
	return nil
}

type Edge struct {
	From  string                     `json:"from"`
	To    string                     `json:"to"`
	On    string                     `json:"on,omitempty"`
	Label *string                    `json:"label,omitempty"`
	Meta  map[string]json.RawMessage `json:"meta,omitempty"`
}

type Variant struct {
	Name        string   `json:"name"`
	Field       string   `json:"field"`
	Unit        bool     `json:"unit"`
	Description string   `json:"description,omitempty"`
	Aliases     []string `json:"aliases,omitempty"`
	RouteOnly   bool     `json:"route_only"`
	Role        string   `json:"role,omitempty"`
	Payload     string   `json:"payload,omitempty"`
	From        []string `json:"from,omitempty"`
	To          []string `json:"to,omitempty"`
}

// Declaration maps compact syntax to a host record's serialized keys.
type Declaration struct {
	Type     string `json:"type"`
	Required string `json:"required"`
	Default  string `json:"default"`
}

type Schema struct {
	Fields       map[string]Declaration `json:"fields"`
	Entry        string                 `json:"entry"`
	Nodes        string                 `json:"nodes"`
	Edges        string                 `json:"edges"`
	ID           string                 `json:"id"`
	Action       string                 `json:"action"`
	From         string                 `json:"from"`
	To           string                 `json:"to"`
	Port         string                 `json:"port"`
	Requires     string                 `json:"requires"`
	Header       []string               `json:"header"`
	Footer       []string               `json:"footer"`
	Name         string                 `json:"name"`
	Kinds        []Variant              `json:"kinds"`
	Ports        []Variant              `json:"ports"`
	KindRequired bool                   `json:"kind_required"`
	DefaultPort  string                 `json:"default_port"`
	Rules        struct {
		EdgeKey     string `json:"edge_key,omitempty"`
		EdgeRule    string `json:"edge_rule,omitempty"`
		OutcomeRule string `json:"outcome_rule,omitempty"`
		Reachable   bool   `json:"reachable"`
		Acyclic     bool   `json:"acyclic"`
		UniqueEdges bool   `json:"unique_edges"`
	} `json:"rules"`
}

type Hint struct {
	Path     string   `json:"path,omitempty"`
	Excluded []string `json:"excluded,omitempty"`
	Field    string   `json:"field,omitempty"`
	Kind     string   `json:"kind"`
	Nodes    []string `json:"nodes,omitempty"`
	Names    []string `json:"names,omitempty"`
}

// Span indexes UTF-8 bytes from the start up to, but excluding, the end.
type Span [2]int

// Conflict identifies the first occurrence of a duplicate connection.
type Conflict struct {
	Path string `json:"path"`
	Span *Span  `json:"span"`
}

// Error gives the field path and the offending route when one exists.
type Error struct {
	Document string    `json:"document"`
	Path     string    `json:"path"`
	Message  string    `json:"message"`
	Span     *Span     `json:"span"`
	Route    []Span    `json:"route"`
	Conflict *Conflict `json:"conflict,omitempty"`
}

func (e *Error) Error() string {
	return fmt.Sprintf("%s: %s: %s", e.Document, e.Path, e.Message)
}
