use crate::error::AppError;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

/// A struct for housing select results from the SQLite database to be sent to the frontend.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session
{
    session_id: i64,
    start_ts: DateTime<Utc>,
    end_ts: DateTime<Utc>,
    duration_seconds: i64,
    notes: Option<String>,
}


/// A struct for housing session data to be sent to the SQLite database.
#[derive(Serialize, Deserialize, Clone)]
pub struct SessionRust
{
    pub game: String,
    pub start_ts: DateTime<Utc>,
    pub end_ts: DateTime<Utc>,
    pub duration_seconds: i64,
    pub notes: Option<String>,
    pub process_name: String,
}

/// A struct for storing game IDs, game titles and cover art.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Game
{
    game_id: i64,
    title: String,
    cover_path: Option<String>,
    status: String,
}

/// A struct for play time info on a specific game.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameStats 
{
    game_id: i64,
    total_playtime: i64,
    total_sessions: i64,
    last_played: Option<String>,
    average_session_length: f64,
    average_start_time: Option<String>,
    average_end_time: Option<String>,
}

/// A struct for game play time info for a specific time range.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameTimeRangeStats
{
    game_id: i64,
    range: String,
    total_playtime: i64,
}

/// A struct for global play time info for a specific time range.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalTimeRangeStats
{
    range: String,
    total_playtime: i64
}

/// Opens and returns a sqlite connection.
pub fn open_connection() -> Result<Connection, rusqlite::Error>
{
    let db_path = std::env::current_exe()
        .expect("Failed to locate executable")
        .with_file_name("sessions.db");

    let conn = Connection::open(db_path)?;

    // Enables foreign keys.
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;

    Ok(conn)
}

/// Maps database rows into Session struct
fn map_sessions(row: &rusqlite::Row<'_>) -> Result<Session, rusqlite::Error> 
{
    Ok(Session 
    {
        session_id: row.get(0)?,
        start_ts: row.get(1)?,
        end_ts: row.get(2)?,
        duration_seconds: row.get(3)?,
        notes: row.get(4)?,
    })
}

fn map_game_playtime(row: &rusqlite::Row<'_>) -> Result<GameTimeRangeStats, rusqlite::Error> 
{
    Ok(GameTimeRangeStats 
    {
        game_id: row.get(0)?,
        range: row.get(1)?,
        total_playtime: row.get(2)?,
    })
}

fn map_global_playtime(row: &rusqlite::Row<'_>) -> Result<GlobalTimeRangeStats, rusqlite::Error> 
{
    Ok(GlobalTimeRangeStats 
    {
        range: row.get(0)?,
        total_playtime: row.get(1)?,
    })
}

/// Gets all sessions for a specific game via it's ID.
pub fn get_sessions(game_id: i64) -> Result<Vec<Session>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT
            session_id,
            start_ts,
            end_ts,
            duration_seconds,
            notes
        FROM sessions
        WHERE game_id = ?1")?;
    
    // Maps the rows to a session struct, then pushes structs into a vector.
    let sessions = query.query_map([&game_id], map_sessions)?.collect::<Result<_,_>>()?;

    Ok(sessions)
}

/// Maps database rows to game struct.
fn map_games(row: &rusqlite::Row<'_>) -> Result<Game, rusqlite::Error>
{
    Ok(Game 
    {
        game_id: row.get(0)?,
        title: row.get(1)?,
        cover_path: row.get(2)?,
        status: row.get(3)?,
    })
}

pub fn get_process_names(game_id: Option<i64>) -> Result<Vec<String>, AppError>
{
    let conn = open_connection()?;


    if game_id.is_some()
    {
        let query_string = "
            SELECT
                process_name
            FROM games
                WHERE process_name IS NOT NULL AND game_id = ?1;
        ";
        let mut query = conn.prepare(query_string)?;

        let process_names: Vec<String> = query.query_map([game_id.unwrap()], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<String>, rusqlite::Error>>()?;

        return Ok(process_names)
    }
    else if game_id.is_none()
    {
        let query_string = "
            SELECT
                process_name
            FROM games
                WHERE process_name IS NOT NULL;
        ";
        let mut query = conn.prepare(query_string)?;

        let process_names: Vec<String> = query.query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<String>, rusqlite::Error>>()?;

        return Ok(process_names)
    } 
    else
    {
        return Err(AppError::Message("huh?".to_string()))
    };
}

/// Gets all games in the database and the path to it's cover art.
pub fn get_games() -> Result<Vec<Game>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT 
            games.game_id, 
            games.title,
            game_covers.path,
            games.status
        FROM games
        LEFT JOIN game_covers ON
        games.game_id = game_covers.game_id;")?;

    // Maps the rows to a Game struct, then pushes structs into a vector.
    let games: Vec<Game> = query.query_map([], map_games)?.collect::<Result<_,_>>()?;

    Ok(games)
}

/// Maps database rows to game stats struct.
fn map_game_stats(row: &rusqlite::Row<'_>) -> Result<GameStats, rusqlite::Error>
{
    Ok(GameStats 
    {
        game_id: row.get(0)?,
        total_playtime: row.get(1)?,
        total_sessions: row.get(2)?,
        last_played: row.get(3)?,
        average_session_length: row.get(4)?,
        average_start_time: row.get(5)?,
        average_end_time: row.get(6)?,
    })
}

fn get_stats_with_conn(
    conn: &Connection,
    game_id: i64
) -> Result<GameStats, AppError>
{
    let mut query = conn.prepare(
        " WITH totals as (
                SELECT
                    ?1 AS game_id,
                    COALESCE(SUM(duration_seconds), 0) AS total_duration_seconds,
                    COUNT(session_id) AS session_count,
                    MAX(start_ts) AS last_start_ts,
                    COALESCE(AVG(duration_seconds), 0.0) AS avg_duration_seconds,
                    AVG(SIN(2 * PI() * CAST(strftime('%s', start_ts) AS INTEGER) / 86400.0)) AS start_sin,
                    AVG(COS(2 * PI() * CAST(strftime('%s', start_ts) AS INTEGER) / 86400.0)) AS start_cos,
                    AVG(SIN(2 * PI() * CAST(strftime('%s', end_ts) AS INTEGER) / 86400.0)) AS end_sin,
                    AVG(COS(2 * PI() * CAST(strftime('%s', end_ts) AS INTEGER) / 86400.0)) AS end_cos
                FROM sessions
                WHERE game_id = ?1
        ),
        means AS (
            SELECT *,
                (CAST(ROUND(ATAN2(start_sin, start_cos) * 86400.0 / (2 * PI()))
                    AS INTEGER) + 86400) % 86400 AS start_seconds,
                (CAST(ROUND(ATAN2(end_sin, end_cos) * 86400.0 / (2 * PI()))
                    AS INTEGER) + 86400) % 86400 AS end_seconds
            FROM totals
        )
        SELECT
            ?1 AS game_id,
            total_duration_seconds,
            session_count,
            last_start_ts,
            avg_duration_seconds,
            CASE WHEN start_seconds IS NOT NULL
                THEN printf('%02d:%02d', start_seconds / 3600, start_seconds % 3600 / 60)
            END AS avg_start_time,
            CASE WHEN end_seconds IS NOT NULL
                THEN printf('%02d:%02d', end_seconds / 3600, end_seconds % 3600 / 60)
            END AS avg_end_time
        FROM means;")?;
    
    let mut game_stats = query.query_row([&game_id], map_game_stats)?;

    // If last played is empty, meaning the user hasn't played it, then "Not Played" is assinged to last_played.
    if game_stats.last_played.is_none()
    {
        game_stats.last_played = Some("Not Played".to_string());
    }

    Ok(game_stats)
}

/// Gets total playtime, total sessions and the timestamp of the previous session.
pub fn get_stats(game_id: i64) -> Result<GameStats, AppError>
{
    let conn = open_connection()?;

    get_stats_with_conn(&conn, game_id)

}

pub fn get_game_by_id(game_id: i64) -> Result<Game, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT 
            games.game_id, 
            games.title,
            game_covers.path,
            games.status
        FROM games
        LEFT JOIN game_covers ON games.game_id = game_covers.game_id
        WHERE games.game_id = ?1;"
    )?;

    let game = query.query_row([&game_id], map_games)?;

    Ok(game)
}

pub fn update_status(game_id: i64, status: &str) -> Result<(), AppError>
{
    let conn = open_connection()?;

    let _ = conn.execute(
        "UPDATE games
            SET status = ?1
        WHERE game_id = ?2;", 
        params![&status, &game_id])?;

    Ok(())
}

pub fn get_game_weekly_playtime(game_id: i64) -> Result<Vec<GameTimeRangeStats>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT
            ?1 AS game_id, 
            strftime('%Y-%W', start_ts) as week,
            SUM(duration_seconds) as total_playtime_weekly
        FROM sessions
        WHERE game_id = ?1
        GROUP BY week;"
    )?;

    let result: Vec<GameTimeRangeStats> = query.query_map([game_id], map_game_playtime)?.collect::<Result<_,_>>()?;

    Ok(result)
}

pub fn get_game_monthly_playtime(game_id: i64) -> Result<Vec<GameTimeRangeStats>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT
            ?1 AS game_id, 
            strftime('%Y-%m', start_ts) as month,
            SUM(duration_seconds) as total_playtime_monthly
        FROM sessions
        WHERE game_id = ?1
        GROUP BY month;"
    )?;

    let result: Vec<GameTimeRangeStats> = query.query_map([game_id], map_game_playtime)?.collect::<Result<_,_>>()?;

    Ok(result)
}

pub fn get_game_yearly_playtime(game_id: i64) -> Result<Vec<GameTimeRangeStats>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT
            ?1 AS game_id, 
            strftime('%Y', start_ts) as year,
            SUM(duration_seconds) as total_playtime_yearly
        FROM sessions
        WHERE game_id = ?1
        GROUP BY year;"
    )?;

    let result: Vec<GameTimeRangeStats> = query.query_map([game_id], map_game_playtime)?.collect::<Result<_,_>>()?;

    Ok(result)
}

pub fn get_global_weekly_playtime() -> Result<Vec<GlobalTimeRangeStats>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT 
            strftime('%Y-%W', start_ts) as week,
            SUM(duration_seconds) as total_playtime_weekly
        FROM sessions
        GROUP BY week;"
    )?;

    let result: Vec<GlobalTimeRangeStats> = query.query_map([], map_global_playtime)?.collect::<Result<_,_>>()?;

    Ok(result)
}

pub fn get_global_monthly_playtime() -> Result<Vec<GlobalTimeRangeStats>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT 
            strftime('%Y-%m', start_ts) as month,
            SUM(duration_seconds) as total_playtime_monthly
        FROM sessions
        GROUP BY month;"
    )?;

    let result: Vec<GlobalTimeRangeStats> = query.query_map([], map_global_playtime)?.collect::<Result<_,_>>()?;

    Ok(result)
}

pub fn get_global_yearly_playtime() -> Result<Vec<GlobalTimeRangeStats>, AppError>
{
    let conn = open_connection()?;

    let mut query = conn.prepare(
        "SELECT 
            strftime('%Y', start_ts) as year,
            SUM(duration_seconds) as total_playtime_yearly
        FROM sessions
        GROUP BY year;"
    )?;

    let result: Vec<GlobalTimeRangeStats> = query.query_map([], map_global_playtime)?.collect::<Result<_,_>>()?;

    Ok(result)
}

/// Creates the tables used in the program.
pub fn create_tables(conn: &Connection) -> Result<(), AppError>
{
    conn.execute_batch(
        "       
        CREATE TABLE IF NOT EXISTS games (
            game_id INTEGER PRIMARY KEY,
            title TEXT UNIQUE NOT NULL,
            status TEXT,
            process_name TEXT
        );

        CREATE TABLE IF NOT EXISTS sessions (
            session_id INTEGER PRIMARY KEY,
            game_id INTEGER NOT NULL,
            start_ts TEXT NOT NULL,
            end_ts TEXT NOT NULL,
            duration_seconds INTEGER NOT NULL,
            notes TEXT,
            FOREIGN KEY (game_id) REFERENCES games(game_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS game_covers (
            game_id INTEGER PRIMARY KEY,
            path TEXT UNIQUE,
            FOREIGN KEY (game_id) REFERENCES games(game_id) ON DELETE CASCADE
        );
        "
    )?;

    Ok(())
}

pub fn insert_data(conn: &Connection, session_data: SessionRust, insert_process: bool) -> Result<(), AppError>
{
    if session_data.game.trim().is_empty()
    {
        return Err(AppError::Message(
            "Title cannot be empty!".to_string()
        ));
    }

    if session_data.duration_seconds.is_negative()
    {
        return Err(AppError::Message(
            "Duration cannot be negative!".to_string()
        ));
    }

    create_tables(conn)?;

    let start_str = session_data.start_ts.to_rfc3339();
    let end_str = session_data.end_ts.to_rfc3339();

    let tx = conn.unchecked_transaction()?;

    // Inserts the game if it doesn't exist.
    // Populates the process name if one hasn't been assigned.

    if insert_process 
    {
        tx.execute(
            "INSERT INTO games (title, process_name)
            VALUES (?1, NULLIF(?2, ''))
            ON CONFLICT(title) DO UPDATE
            SET process_name = excluded.process_name
            WHERE games.process_name IS NULL
                OR games.process_name = '';",
            params![
                &session_data.game,
                &session_data.process_name
            ]
        )?;
    }
    else
    {
        tx.execute(
            "INSERT INTO games (title)
            VALUES (?1)
            ON CONFLICT(title) DO NOTHING;",
            params![&session_data.game]
        )?;
    }

    // Gets the game ID after inserting the game.
    let game_id: i64 = tx.query_row(
        "SELECT game_id
         FROM games
         WHERE title = ?1;",
        [&session_data.game],
        |row| row.get(0)
    )?;

    // Inserts the session.
    tx.execute(
        "INSERT INTO sessions (
            game_id,
            start_ts,
            end_ts,
            duration_seconds,
            notes
         )
         VALUES (?1, ?2, ?3, ?4, ?5);",
        params![
            game_id,
            start_str,
            end_str,
            session_data.duration_seconds,
            session_data.notes
        ]
    )?;

    tx.commit()?;

    Ok(())
}

pub fn edit_session_notes(session_id: i64, updated_notes: &str) -> Result<(), AppError>
{
    let conn = open_connection()?;
    let mut query = conn.prepare(
        "
        UPDATE sessions
        SET notes = ?1
        WHERE session_id = ?2;
        ")?;

    let _ = query.execute((updated_notes, &session_id));

    Ok(())
}

pub fn insert_cover_art(game_id: i64, cover_url: &str, is_auto_fetch: bool) -> Result<(), AppError>
{
    let conn = open_connection()?;

    let mut query = if is_auto_fetch
    {
        conn.prepare(
        "
        INSERT INTO game_covers (game_id, path) VALUES (?1, ?2) 
        ON CONFLICT(game_id) DO UPDATE SET path = excluded.path 
        WHERE game_covers.path IS NULL;
        ")? 
    }
    else 
    {
        conn.prepare(
        "
        INSERT INTO game_covers (game_id, path) VALUES (?1, ?2)
        ON CONFLICT(game_id) DO UPDATE SET path = excluded.path;
        ")?
    };

    let _ = query.execute((&game_id, &cover_url))?;
    
    Ok(())
}

pub fn insert_process(game_id: i64, process_name: &str) -> Result<(), AppError>
{
    let conn = open_connection()?;

    let affected = conn.execute(
        "UPDATE games
         SET process_name = ?1
         WHERE game_id = ?2;",
        params![process_name, game_id]
    )?;

    if affected == 0
    {
        return Err(AppError::Message("Game not found".to_string()));
    }

    Ok(())
}

#[cfg(test)]
mod tests
{
    use super::*;
    use chrono::TimeZone;
    
    #[test]
    fn test_insert_good_data()
    {
        let conn = Connection::open_in_memory().unwrap();
        // Struct with empty session notes.
        let good_session_full = SessionRust 
        {
            game: String::from("Cyberpunk 2077"),
            start_ts: Utc.with_ymd_and_hms(2023, 10, 1, 14, 0, 0).unwrap(),
            end_ts: Utc.with_ymd_and_hms(2023, 10, 1, 16, 0, 0).unwrap(),
            duration_seconds: 7200,
            notes: Some(String::from("Completed main questline")),
            process_name: String::from("")
        };

        // Struct with populated session notes.
        let good_session_minimal = SessionRust 
        {
            game: String::from("Stardew Valley"),
            start_ts: Utc.with_ymd_and_hms(2023, 10, 2, 9, 0, 0).unwrap(),
            end_ts: Utc.with_ymd_and_hms(2023, 10, 2, 9, 30, 0).unwrap(),
            duration_seconds: 1800,
            notes: None,
            process_name: String::from("")
        };
        
        // Both session data structs are inserted to database.
        let result_one = insert_data(&conn, good_session_full, false);
        let result_two = insert_data(&conn, good_session_minimal, false);
        
        // Checks that both were successfull
        assert!(result_one.is_ok());
        assert!(result_two.is_ok());
    }

    #[test]
    fn test_insert_empty_title()
    {
        let conn = Connection::open_in_memory().unwrap();

        // Struct with an empty title
        let edge_case_empty_title = SessionRust 
        {
            game: String::from(""), 
            start_ts: Utc::now(),
            end_ts: Utc::now(),
            duration_seconds: 0,
            notes: None,
            process_name: String::from("")
        };

        // Struct data is inserted into database, error expected.
        let result_one = insert_data(&conn, edge_case_empty_title, false);

        // Checks if error returned.
        assert!(result_one.is_err());
    }

    #[test]
    fn test_insert_minus_int()
    {
        let conn = Connection::open_in_memory().unwrap();

        let bad_session_negative_time = SessionRust 
        {
            game: String::from("Tenet: The Game"),
            start_ts: Utc.with_ymd_and_hms(2023, 10, 5, 12, 0, 0).unwrap(),
            end_ts: Utc.with_ymd_and_hms(2023, 10, 5, 10, 0, 0).unwrap(), 
            duration_seconds: -7200, 
            notes: Some(String::from("Time is moving backwards")),
            process_name: String::from("")
        };

        let result_one = insert_data(&conn, bad_session_negative_time, false);

        assert!(result_one.is_err());
    }

    #[test]
    fn test_duration_zero()
    {
        let conn = Connection::open_in_memory().unwrap();

        let edge_case_zero_duration = SessionRust 
        {
            game: String::from("Accidental Launch"),
            start_ts: Utc.with_ymd_and_hms(2023, 10, 6, 8, 0, 0).unwrap(),
            end_ts: Utc.with_ymd_and_hms(2023, 10, 6, 8, 0, 0).unwrap(),
            duration_seconds: 0,
            notes: None,
            process_name: String::from("")
        };

        let result_one = insert_data(&conn, edge_case_zero_duration, false);

        assert!(result_one.is_ok());
    }

    #[test] 
    fn insert_large_string()
    {
        let conn = Connection::open_in_memory().unwrap();
        
        let edge_case_huge_string = SessionRust 
        {
            game: String::from("Skyrim"),
            start_ts: Utc.with_ymd_and_hms(2023, 10, 7, 18, 0, 0).unwrap(),
            end_ts: Utc.with_ymd_and_hms(2023, 10, 7, 20, 0, 0).unwrap(),
            duration_seconds: 7200,
            notes: Some("A".repeat(10_000)),
            process_name: String::from("")
        };

        let result_one = insert_data(&conn, edge_case_huge_string, false);

        assert!(result_one.is_ok());
    }
}

#[cfg(test)]
mod db_query_tests 
{
    use super::*;

    /// Helper function to create an in-memory DB and create tables.
    fn setup_memory_db() -> Connection 
    {
        let conn = Connection::open_in_memory().unwrap();
        create_tables(&conn).unwrap();
        conn
    }

    #[test]
    fn test_create_tables_execution() 
    {
        let conn = Connection::open_in_memory().unwrap();
        let result = create_tables(&conn);
        assert!(result.is_ok(), "Tables should be created without errors");
    }

    #[test]
    fn test_insert_and_get_stats()
    {
        let conn = setup_memory_db();

        conn.execute(
            "INSERT INTO games (title) VALUES ('Test Game 1')",
            []
        ).unwrap();

        let game_id = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO sessions
                (game_id, start_ts, end_ts, duration_seconds, notes)
            VALUES
                (?1, '2023-10-01T12:00:00Z',
                '2023-10-01T13:00:00Z', 3600, 'Beat the first boss')",
            [&game_id]
        ).unwrap();

        conn.execute(
            "INSERT INTO sessions
                (game_id, start_ts, end_ts, duration_seconds, notes)
            VALUES
                (?1, '2023-10-02T12:00:00Z',
                '2023-10-02T12:30:00Z', 1800, 'Grinding')",
            [&game_id]
        ).unwrap();

        let stats = get_stats_with_conn(&conn, game_id).unwrap();

        assert_eq!(stats.game_id, game_id);
        assert_eq!(stats.total_playtime, 5400);
        assert_eq!(stats.total_sessions, 2);

        assert_eq!(
            stats.last_played.as_deref(),
            Some("2023-10-02T12:00:00Z")
        );

        assert_eq!(stats.average_session_length, 2700.0);
        assert_eq!(stats.average_start_time.as_deref(), Some("12:00"));
        assert_eq!(stats.average_end_time.as_deref(), Some("12:45"));
    }

    #[test]
    fn test_mapping_games_with_cover() 
    {
        let conn = setup_memory_db();
        
        conn.execute("INSERT INTO games (title, status) VALUES ('Cover Game', 'played')", []).unwrap();
        let game_id = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO game_covers (game_id, path) VALUES (?1, 'https://example.com/cover.jpg')",
            [&game_id]
        ).unwrap();

        let mut query = conn.prepare(
            "SELECT games.game_id, games.title, game_covers.path, status 
             FROM games 
             LEFT JOIN game_covers ON games.game_id = game_covers.game_id 
             WHERE games.game_id = ?1;"
        ).unwrap();

        let game = query.query_row([&game_id], map_games).unwrap();
        assert_eq!(game.title, "Cover Game");
        assert_eq!(game.cover_path, Some("https://example.com/cover.jpg".to_string()));
    }

    #[test]
    fn test_get_sessions() 
    {
        let conn = setup_memory_db();
        
        conn.execute("INSERT INTO games (title) VALUES ('Session Test Game')", []).unwrap();
        let game_id = conn.last_insert_rowid();

        // Insert a session
        conn.execute(
            "INSERT INTO sessions (game_id, start_ts, end_ts, duration_seconds, notes) 
             VALUES (?1, '2023-10-01T12:00:00Z', '2023-10-01T13:00:00Z', 3600, 'Original Note')",
             [&game_id]
        ).unwrap();

        // Test fetching the session
        let mut query = conn.prepare("SELECT session_id, start_ts, end_ts, duration_seconds, notes FROM sessions WHERE game_id = ?1").unwrap();
        let sessions: Vec<Session> = query.query_map([&game_id], map_sessions).unwrap().map(Result::unwrap).collect();
        
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].duration_seconds, 3600);
    }

    #[test]
    fn test_edit_session_notes() 
    {
        let conn = setup_memory_db();
        
        conn.execute("INSERT INTO games (title) VALUES ('Notes Game')", []).unwrap();
        let game_id = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO sessions (game_id, start_ts, end_ts, duration_seconds, notes) 
             VALUES (?1, '2023-10-01T12:00:00Z', '2023-10-01T13:00:00Z', 3600, 'Original Note')",
             [&game_id]
        ).unwrap();
        let session_id = conn.last_insert_rowid();

        // Simulate edit_session_notes
        conn.execute(
            "UPDATE sessions SET notes = ?1 WHERE session_id = ?2",
            ["Updated Note", &session_id.to_string()]
        ).unwrap();

        // Verify the update
        let updated_note: String = conn.query_row(
            "SELECT notes FROM sessions WHERE session_id = ?1",
            [&session_id],
            |row| row.get(0)
        ).unwrap();

        assert_eq!(updated_note, "Updated Note");
    }
}