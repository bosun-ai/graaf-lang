# Reporting a security issue

Report suspected vulnerabilities privately to the maintainers. Use [GitHub private vulnerability reporting](https://github.com/bosun-ai/graaf-lang/security/advisories/new) when available. Otherwise, contact a repository maintainer privately to arrange a reporting channel. Keep the reproducer out of public issues and pull requests.

Include the revision, operating system, enabled features, schema, smallest synthetic document that demonstrates the issue and the observed effect. Replace secrets, repository identifiers and private payloads. Graph differences, source diagnostics and traces may disclose their inputs.

## Handling untrusted graphs

- Apply input and resource limits appropriate for the application. Parsing, source retention, diagnostics, analysis and rendering have different memory costs. Limit both the number and length of paths requested from a traversal.
- Choose the host schema and mandatory policy in trusted code. Graaf reads data. A host that dispatches work, resolves paths or invokes a custom deserializer owns the resulting permissions and effects.
- Require a successful check and positive evidence for mandatory claims. Include all transitions available in the host. A missing edge in a partial export cannot establish absence from the original graph.
- Avoid exposing half-written documents. When replacing a file, stage output in an appropriate private directory, check writes and flushing, then install the result.

The project is pre-release. Include the exact commit when reporting a problem.
