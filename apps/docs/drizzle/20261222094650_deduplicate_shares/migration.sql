-- Reset existing shares before switching to content-based deduplication.
DROP TABLE `shares`;
--> statement-breakpoint
CREATE TABLE `shares` (
	`id` text PRIMARY KEY NOT NULL,
	`content_hash` text UNIQUE,
	`text` text NOT NULL,
	`tokenizer` text NOT NULL,
	`model` text NOT NULL,
	`exact_tokens` integer,
	`locale` text NOT NULL,
	`created_at` text DEFAULT (CURRENT_TIMESTAMP) NOT NULL
) STRICT;