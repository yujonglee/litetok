-- Retire UUID shares. New IDs are SHA-256 digests of the validated share inputs.
DROP TABLE `shares`;
--> statement-breakpoint
CREATE TABLE `shares` (
	`id` text PRIMARY KEY NOT NULL,
	`text` text NOT NULL,
	`tokenizer` text NOT NULL,
	`model` text NOT NULL,
	`exact_tokens` integer,
	`locale` text NOT NULL,
	`created_at` text DEFAULT (CURRENT_TIMESTAMP) NOT NULL
) STRICT;