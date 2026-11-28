ALTER TABLE apps ADD COLUMN IF NOT EXISTS additional_information jsonb NOT NULL DEFAULT '{}'::jsonb;
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM information_schema.columns WHERE table_schema='v1' AND table_name='clients' AND column_name='additionalinformation') THEN
    UPDATE apps a SET additional_information = c.additionalInformation::jsonb
    FROM v1.clients c
    WHERE a.client_id = c.cid AND c.additionalInformation IS NOT NULL
      AND c.additionalInformation <> '' AND c.additionalInformation IS JSON;
  END IF;
END $$;
SELECT count(*) AS apps_with_info FROM apps WHERE additional_information <> '{}'::jsonb;
