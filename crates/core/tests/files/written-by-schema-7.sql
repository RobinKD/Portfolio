-- Fictitious rows exactly as version 7 of the schema stores them, after those of
-- written-by-schema-4.sql to written-by-schema-6.sql. Never edit them: such files exist.
INSERT INTO "asset" VALUES('c0a80101-0000-4000-8000-000000000010','Société Vendue à découvert','VAD','stock','EUR','2024-01-01T00:04:01.000000Z',NULL);
INSERT INTO "transaction" VALUES('c0a80101-0000-4000-8000-000000000011','ed3d2f96-1b34-42c0-b8e0-db888de7bba3','c0a80101-0000-4000-8000-000000000010','short_sell','2025-06-02','10:30','8','50.5','EUR','1.2','EUR','à couvrir','2024-01-01T00:04:02.000000Z',NULL);
INSERT INTO "transaction" VALUES('c0a80101-0000-4000-8000-000000000012','ed3d2f96-1b34-42c0-b8e0-db888de7bba3','c0a80101-0000-4000-8000-000000000010','buy_back','2025-07-02',NULL,'8','44.25','EUR','1.2','EUR',NULL,'2024-01-01T00:04:03.000000Z',NULL);
INSERT INTO "income" VALUES('c0a80101-0000-4000-8000-000000000013','ed3d2f96-1b34-42c0-b8e0-db888de7bba3','c0a80101-0000-4000-8000-000000000010','borrow_fee','2025-06-30','0.85','0','EUR',NULL,'2024-01-01T00:04:04.000000Z',NULL);
INSERT INTO "income" VALUES('c0a80101-0000-4000-8000-000000000014','ed3d2f96-1b34-42c0-b8e0-db888de7bba3','c0a80101-0000-4000-8000-000000000010','owed_dividend','2025-06-20','4','0','EUR','dû au prêteur','2024-01-01T00:04:05.000000Z',NULL);
