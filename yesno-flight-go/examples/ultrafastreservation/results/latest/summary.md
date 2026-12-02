# yesno d1cecdb vs PostgreSQL: capacity sweep (onsale-spike)

## Capacity: onsale-spike · direct

| Backend | Highest rate kept up (sessions/s/event) |
|---|---|
| yesnodb | 3000 |
| PostgreSQL | 600 |

| Backend | Peak | Seats sold | Hold p50 | Hold p99 | Confirm p50 | Confirm p99 | Errors | Kept up | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 300 | 16357 | 2.5 ms | 4.2 ms | 2.5 ms | 4.1 ms | 0 | yes | yes |
| yesnodb | 600 | 31227 | 2.5 ms | 6.6 ms | 2.6 ms | 4.7 ms | 0 | yes | yes |
| yesnodb | 900 | 45116 | 2.4 ms | 4.3 ms | 2.6 ms | 4.3 ms | 0 | yes | yes |
| yesnodb | 1200 | 58730 | 2.4 ms | 4.7 ms | 2.6 ms | 4.9 ms | 0 | yes | yes |
| yesnodb | 1500 | 70608 | 2.3 ms | 5.6 ms | 2.6 ms | 5.6 ms | 0 | yes | yes |
| yesnodb | 2000 | 88251 | 2.2 ms | 6.0 ms | 2.5 ms | 6.6 ms | 0 | yes | yes |
| yesnodb | 3000 | 117046 | 1.8 ms | 6.3 ms | 2.5 ms | 7.0 ms | 0 | yes | yes |
| yesnodb | 4500 | 144792 | 3.0 ms | 237 ms | 4.7 ms | 259 ms | 0 | – | yes |
| PostgreSQL | 300 | 16361 | 2.5 ms | 4.1 ms | 2.4 ms | 4.2 ms | 0 | yes | yes |
| PostgreSQL | 600 | 31213 | 2.5 ms | 38 ms | 2.5 ms | 44 ms | 0 | yes | yes |
| PostgreSQL | 900 | 44869 | 228 ms | 4.5 s | 161 ms | 4.3 s | 0 | – | yes |
| PostgreSQL | 1200 | 58062 | 1.0 s | 11 s | 615 ms | 10 s | 0 | – | yes |
| PostgreSQL | 1500 | 68272 | 1.9 s | 16 s | 1.0 s | 15 s | 0 | – | yes |

## onsale-spike · 300 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 7943 | 685 | 16357 | 2.5 ms | 4.2 ms | 4.1 ms | 0 | 0 | yes |
| PostgreSQL | 7943 | 687 | 16361 | 2.5 ms | 4.1 ms | 4.2 ms | 0 | 0 | yes |

## onsale-spike · 600 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 15190 | 1314 | 31227 | 2.5 ms | 6.6 ms | 4.7 ms | 0 | 0 | yes |
| PostgreSQL | 15190 | 1312 | 31213 | 2.5 ms | 38 ms | 44 ms | 0 | 0 | yes |

## onsale-spike · 900 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 21977 | 1939 | 45116 | 2.4 ms | 4.3 ms | 4.3 ms | 0 | 0 | yes |
| PostgreSQL | 21870 | 1607 | 44869 | 228 ms | 4.5 s | 4.3 s | 0 | 0 | yes |

## onsale-spike · 1200 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 28258 | 2471 | 58730 | 2.4 ms | 4.7 ms | 4.9 ms | 0 | 0 | yes |
| PostgreSQL | 27945 | 1778 | 58062 | 1.0 s | 11 s | 10 s | 0 | 0 | yes |

## onsale-spike · 1500 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 34011 | 3148 | 70608 | 2.3 ms | 5.6 ms | 5.6 ms | 0 | 0 | yes |
| PostgreSQL | 33545 | 1899 | 68272 | 1.9 s | 16 s | 15 s | 0 | 0 | yes |

## onsale-spike · 2000 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 42902 | 3878 | 88251 | 2.2 ms | 6.0 ms | 6.6 ms | 0 | 0 | yes |

## onsale-spike · 3000 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 56941 | 5183 | 117046 | 1.8 ms | 6.3 ms | 7.0 ms | 0 | 0 | yes |

## onsale-spike · 4500 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 70737 | 6147 | 144792 | 3.0 ms | 237 ms | 259 ms | 0 | 0 | yes |

