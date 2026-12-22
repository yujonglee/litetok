CREATE TABLE IF NOT EXISTS `shares` (
	`id` text PRIMARY KEY NOT NULL,
	`text` text NOT NULL,
	`tokenizer` text NOT NULL,
	`locale` text NOT NULL,
	`created_at` text DEFAULT (CURRENT_TIMESTAMP) NOT NULL
) STRICT;
