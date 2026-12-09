export type Sport =
  | 'run'
  | 'trail_run'
  | 'ride'
  | 'gravel_ride'
  | 'mtb'
  | 'hike'
  | 'walk'
  | 'swim';

export type Visibility = 'public' | 'followers' | 'private';

export interface User {
  id: string;
  username: string;
  email: string;
  display_name: string;
  bio: string | null;
  avatar_url: string | null;
  city: string | null;
  country: string | null;
  weight_kg: number | null;
  ftp_watts: number | null;
  max_hr: number | null;
  resting_hr: number | null;
  privacy_default: Visibility;
  privacy_zone_lat: number | null;
  privacy_zone_lng: number | null;
  privacy_zone_radius_m: number;
  created_at: string;
}

export interface AthleteSummary {
  id: string;
  username: string;
  display_name: string;
  avatar_url: string | null;
  city: string | null;
  country: string | null;
}

export interface Gear {
  id: string;
  user_id: string;
  name: string;
  brand: string | null;
  model: string | null;
  gear_type: 'shoes' | 'bike';
  max_distance_m: number | null;
  total_distance_m: number;
  is_default: boolean;
  retired: boolean;
  created_at: string;
}

export interface FeedItem {
  id: string;
  user_id: string;
  title: string;
  description: string | null;
  sport_type: Sport;
  visibility: Visibility;
  start_time: string;
  elapsed_seconds: number;
  moving_seconds: number;
  distance_meters: number;
  elevation_gain_meters: number;
  avg_speed_mps: number;
  relative_effort: number | null;
  encoded_polyline: string | null;
  kudos_count: number;
  comment_count: number;
  has_kudos: boolean;
  athlete_username: string;
  athlete_display_name: string;
  athlete_avatar_url: string | null;
}

export interface Split {
  unit: 'km' | 'mi';
  index: number;
  distance_m: number;
  elapsed_seconds: number;
  pace_sec_per_unit: number;
  elevation_delta_m: number;
  avg_hr: number | null;
  partial: boolean;
}

export interface ActivitySummary {
  id: string;
  user_id: string;
  gear_id: string | null;
  title: string;
  description: string | null;
  sport_type: Sport;
  visibility: Visibility;
  start_time: string;
  timezone: string;
  elapsed_seconds: number;
  moving_seconds: number;
  distance_meters: number;
  elevation_gain_meters: number;
  elevation_loss_meters: number;
  avg_speed_mps: number;
  max_speed_mps: number;
  avg_hr: number | null;
  max_hr: number | null;
  avg_cadence: number | null;
  avg_watts: number | null;
  normalized_power: number | null;
  calories: number | null;
  relative_effort: number | null;
  encoded_polyline: string | null;
  splits_json: Split[];
  created_at: string;
  athlete_username: string;
  athlete_display_name: string;
  athlete_avatar_url: string | null;
}

export interface StreamPoint {
  point_index: number;
  recorded_at: string;
  elapsed_sec: number;
  lat: number;
  lng: number;
  elevation_m: number | null;
  speed_mps: number | null;
  grade_percent: number | null;
  heart_rate: number | null;
  cadence: number | null;
  watts: number | null;
  temperature_c: number | null;
}

export interface Effort {
  id: string;
  segment_id: string;
  segment_name: string;
  elapsed_seconds: number;
  avg_speed_mps: number;
  avg_watts: number | null;
  avg_hr: number | null;
  pr_rank: number | null;
  is_kom: boolean;
  achieved_at: string;
}

export interface ActivityDetail {
  activity: ActivitySummary;
  streams: StreamPoint[];
  efforts: Effort[];
  photos: Photo[];
  kudos_count: number;
  comment_count: number;
  has_kudos: boolean;
  is_owner: boolean;
}

export interface Photo {
  id: string;
  activity_id: string;
  url: string;
  caption: string | null;
  created_at: string;
}

export interface Goal {
  id: string;
  user_id: string;
  title: string;
  metric: 'distance_meters' | 'elevation_gain_meters' | 'moving_seconds' | 'activity_count';
  period: 'week' | 'month' | 'year';
  sport_type: Sport | null;
  target_value: number;
  starts_on: string;
  ends_on: string;
  active: boolean;
  created_at: string;
  current_value: number;
}

export interface Notification {
  id: string;
  user_id: string;
  kind: string;
  payload: Record<string, unknown>;
  read_at: string | null;
  created_at: string;
}

export interface NotificationResponse {
  items: Notification[];
  unread: number;
}

export interface Segment {
  id: string;
  creator_id: string;
  name: string;
  sport_type: Sport;
  distance_meters: number;
  elevation_gain_meters: number;
  avg_grade_percent: number;
  climb_category: number;
  is_hazardous: boolean;
  geojson: string;
  start_lat: number;
  start_lng: number;
  end_lat: number;
  end_lng: number;
  created_at: string;
}

export interface LeaderboardEntry {
  rank: number;
  user_id: string;
  username: string;
  display_name: string;
  avatar_url: string | null;
  elapsed_seconds: number;
  achieved_at: string;
  is_kom: boolean;
}

export interface SegmentDetail {
  segment: Segment;
  leaderboard: LeaderboardEntry[];
  effort_count: number;
}

export interface TrainingWeek {
  week_start: string;
  distance_meters: number;
  elevation_gain_meters: number;
  moving_seconds: number;
  active_days: number;
  sports: Record<string, number>;
}

export interface AthleteStats {
  activity_count: number;
  distance_meters: number;
  elevation_gain_meters: number;
  moving_seconds: number;
}

export interface FollowCounts {
  followers: number;
  following: number;
  is_following: boolean;
  follows_you: boolean;
}

export interface ProfileResponse {
  user: User;
  stats: AthleteStats;
  follow: FollowCounts;
  gear: Gear[];
  training_log: TrainingWeek[];
  records: BestEffortRecord[];
  recent: FeedItem[];
}

export interface BestEffortRecord {
  distance_meters: number;
  elapsed_seconds: number;
  achieved_at: string;
  activity_id: string;
  title: string;
}

export interface CalendarActivity {
  id: string;
  title: string;
  sport_type: Sport;
  visibility: Visibility;
  start_time: string;
  distance_meters: number;
  moving_seconds: number;
  elevation_gain_meters: number;
}

export interface Club {
  id: string;
  owner_id: string;
  name: string;
  description: string | null;
  sport_type: Sport | null;
  city: string | null;
  cover_url: string | null;
  is_private: boolean;
  member_count: number;
  is_member: boolean;
  created_at: string;
}

export interface ClubLeaderboardEntry {
  rank: number;
  user_id: string;
  username: string;
  display_name: string;
  distance_meters: number;
  elevation_gain_meters: number;
  moving_seconds: number;
}

export interface Challenge {
  id: string;
  title: string;
  description: string | null;
  sport_type: Sport | null;
  metric: 'distance_meters' | 'elevation_gain_meters' | 'moving_seconds';
  target_value: number;
  starts_at: string;
  ends_at: string;
  badge_url: string | null;
  participant_count: number;
  joined: boolean;
  current_value: number | null;
  completed_at: string | null;
}

export interface CommentView {
  id: string;
  activity_id: string;
  user_id: string;
  parent_id: string | null;
  body: string;
  created_at: string;
  username: string;
  display_name: string;
  avatar_url: string | null;
}

export interface BeaconView {
  activity_id: string;
  status: 'active' | 'finished' | 'expired';
  title: string;
  sport_type: Sport;
  start_time: string;
  athlete: {
    username: string;
    display_name: string;
    avatar_url: string | null;
  };
  last_point: {
    lat: number;
    lng: number;
    recorded_at: string;
    elapsed_sec: number;
    speed_mps: number | null;
  } | null;
}

export interface AuthResponse {
  user: User;
  access_token: string;
  expires_in: number;
}

export interface LiveStartResponse {
  activity_id: string;
  beacon_token: string;
  websocket: string;
  beacon_path: string;
}

export interface FeedResponse {
  items: FeedItem[];
  next_cursor: string | null;
}
