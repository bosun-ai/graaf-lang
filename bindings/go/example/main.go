package main

import (
	"context"
	"fmt"
	"log"
	"strings"

	"github.com/bosun-ai/graaf-lang/bindings/go"
)

func main() {
	ctx := context.Background()
	engine, err := graaf.New(ctx)
	if err != nil {
		log.Fatal(err)
	}
	defer engine.Close(ctx)

	text := `Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}`
	opts := graaf.Options{Schema: graaf.SchemaNameDag}
	doc, err := engine.ParseDocument(ctx, "release.graaf", text, opts)
	if err != nil {
		log.Fatal(err)
	}
	claim := graaf.Claim{Kind: graaf.ClaimKindCheckpoint, From: "start", Through: "review", To: "ship"}
	verdict, err := doc.Checked().Analysis().Prove(ctx, claim)
	if err != nil {
		log.Fatal(err)
	}
	if verdict.Status == graaf.VerdictStatusCounterexample {
		fmt.Println(strings.Join(verdict.Trace.Path.Nodes, " -> "))
	}

	arrow, err := doc.Edge(2)
	if err != nil {
		log.Fatal(err)
	}
	edit := doc.Edit()
	if err := edit.Disconnect(arrow); err != nil {
		log.Fatal(err)
	}
	fixed, err := edit.Apply(ctx)
	if err != nil {
		log.Fatal(err)
	}
	verdict, err = fixed.Checked().Analysis().Prove(ctx, claim)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(verdict.Status)
}
