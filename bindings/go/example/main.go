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
	opts := graaf.Options{Schema: "Dag"}
	graph, err := engine.Parse(ctx, text, opts)
	if err != nil {
		log.Fatal(err)
	}
	claim := graaf.Claim{Kind: "checkpoint", From: "start", Through: "review", To: "ship"}
	verdict, err := engine.Prove(ctx, graph, claim, opts)
	if err != nil {
		log.Fatal(err)
	}
	if verdict.Status == "counterexample" {
		fmt.Println(strings.Join(verdict.Trace.Path.Nodes, " -> "))
	}

	opts.Selection = []int{0, 1}
	selected, err := engine.Prove(ctx, graph, claim, opts)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(selected.Status)
}
