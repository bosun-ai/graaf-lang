#include "tree_sitter/parser.h"

enum Token { BLOCK_STRING };

// A block is one opaque token. No state survives between tokens, so an edit
// changing the delimiter only needs to rescan the edited string.
void *tree_sitter_graaf_external_scanner_create(void) { return NULL; }
void tree_sitter_graaf_external_scanner_destroy(void *payload) {}
unsigned tree_sitter_graaf_external_scanner_serialize(void *payload, char *buffer) { return 0; }
void tree_sitter_graaf_external_scanner_deserialize(void *payload, const char *buffer, unsigned length) {}

bool tree_sitter_graaf_external_scanner_scan(void *payload, TSLexer *lexer, const bool *valid) {
    if (!valid[BLOCK_STRING]) return false;
    while (lexer->lookahead == ' ' || lexer->lookahead == '\t' ||
           lexer->lookahead == '\n' || lexer->lookahead == '\r')
        lexer->advance(lexer, true);
    if (lexer->lookahead == '>') lexer->advance(lexer, false);

    unsigned quotes = 0;
    while (lexer->lookahead == '"') {
        lexer->advance(lexer, false);
        if (++quotes == 6) lexer->mark_end(lexer);
    }
    if (quotes < 3) return false;
    lexer->result_symbol = BLOCK_STRING;
    // Match graaf-format's delimiter rule. Six quotes always mean an empty
    // block. Only a newline can start a wider delimiter.
    unsigned width = (lexer->lookahead == '\n' || lexer->lookahead == '\r') && quotes != 6
        ? quotes : 3;
    unsigned run = quotes - width;
    if (run >= width) return true;
    while (!lexer->eof(lexer)) {
        run = lexer->lookahead == '"' ? run + 1 : 0;
        lexer->advance(lexer, false);
        if (run == width) {
            lexer->mark_end(lexer);
            return true;
        }
    }
    // While the author edits the closing fence, the rest is still string data.
    lexer->mark_end(lexer);
    return true;
}
