-- Add down migration script here
DROP TABLE storage_items;  -- storages, items の両方を参照しているので最初に
DROP TABLE items;          -- categories を参照しているので storages より先に
DROP TABLE storages;
DROP TABLE categories;
