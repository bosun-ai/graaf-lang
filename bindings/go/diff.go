package graaf

import "context"

// Diff compares checked revisions under one schema.
type Diff struct{ engine *Engine }

// Diff returns the comparison methods for this engine.
func (e *Engine) Diff() Diff { return Diff{e} }

// CompareSchemas compares declarations and checks the supplied documents under both schemas.
func (d Diff) CompareSchemas(ctx context.Context, before, after *Schema, documents []DocumentSource) (SchemaComparison, error) {
	for _, file := range documents {
		if err := checkUTF8(file.Document, file.Source); err != nil {
			return SchemaComparison{}, err
		}
	}
	return d.engine.schemaCompare(ctx, before.definition, after.definition, documents, after.document)
}

func sameSchema(before, after *Checked) error {
	if before.options.Schema != after.options.Schema {
		return &Error{Document: after.options.Document, Path: "schema", Message: "comparisons require the same schema"}
	}
	return nil
}

// Compare checks the same policies on both sides, using any explicit ID renames.
func (d Diff) Compare(ctx context.Context, before, after *Checked, renames []Rename, claims []Claim) (Comparison, error) {
	if err := sameSchema(before, after); err != nil {
		return Comparison{}, err
	}
	return d.engine.compare(ctx, before.graph, after.graph, renames, claims, before.options)
}

// CompareBy matches nodes by a JSON pointer to a unique string, for example /meta/key.
func (d Diff) CompareBy(ctx context.Context, before, after *Checked, identity string) (Comparison, error) {
	if err := sameSchema(before, after); err != nil {
		return Comparison{}, err
	}
	return d.engine.compareBy(ctx, before.graph, after.graph, identity, before.options)
}

// Changed reports a different policy decision. Two counterexamples can follow different paths.
func (p Policy) Changed() bool { return p.Before.Status != p.After.Status }

// String describes the structural and policy changes in this comparison.
func (c Comparison) String() string { return c.Summary }
